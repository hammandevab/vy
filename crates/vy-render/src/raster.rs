//! Software rasterizer for display lists (SPEC §6).
//!
//! Every op is drawn in order, later over earlier (SPEC-6.1.3). Coordinates
//! are logical pixels scaled by `scale` to physical pixels (SPEC-6.3.1).
//! Headless and windowed rendering share this code (SPEC-11.3.2): [`render`]
//! is the reference, and [`crate::Renderer`] runs the same `Canvas` over
//! regions of the canvas, as described at `Canvas`.
//!
//! Two things bound the host's own work here (SPEC-5.3.3, SPEC-9.3.1):
//!
//! - **The clip stack is incremental.** Each `CLIP_PUSH` adds a level that
//!   knows the analytic intersection of the rectangles so far; a mask is
//!   built only when an op needs one, from the parent's level, over the
//!   shape's own bounds, and kept for the level's life, so a push or pop
//!   never rebuilds the whole stack, a plain-rectangle clip's mask is a
//!   memset of pixels computed with the scan converter's rounding, and ops
//!   are cut to the clip's bounds before they are filled (see [`Clip`]).
//! - **The frame has a work budget.** Every op is charged units proportional
//!   to the pixels it makes the rasterizer touch ([`Budget`]); when the
//!   budget runs out the rest of the list is not drawn and [`RasterReport`]
//!   says so, so a legal list of 65 536 full-screen fills costs the main
//!   process a bounded amount of time instead of minutes.
//! - **Speed never changes a byte (SPEC-13.2.1, SPEC-2.1.5).** The goldens
//!   are what tiny-skia draws through a clip mask, and the budget is what
//!   M3 charged; the fast paths reproduce both exactly. Under plain
//!   rectangular clips no mask is built: ops are cut to the clip's pixels
//!   (where a plain clip's mask is 255, the identity in tiny-skia's
//!   arithmetic) and opaque fills are drawn with an alpha a hair below one
//!   ([`ALPHA_BELOW_ONE`]), so tiny-skia keeps the source-over blend a mask
//!   forces instead of switching to its source blend; the mask's cost is
//!   still charged, once per level. Rectangles on whole pixels are filled
//!   here with tiny-skia's low-precision integer arithmetic, and glyphs and
//!   images are composited here with its high-precision float arithmetic
//!   ([`over_highp`]), without a pixmap and three compiled pipelines per
//!   glyph. Masks of rounded clips come from a pool and are cleared over
//!   what they covered. `raster_reference.rs` keeps the M3 rasterizer for
//!   the tests that compare the two byte for byte.

use crate::image::{ImageCache, RgbaImage};
use crate::picture::{PicturePlace, Tint};
use crate::scene3d::Charge;
use crate::text::TextEngine;
use cosmic_text::{SwashContent, SwashImage};
use tiny_skia::{
    Color, FillRule, IntSize, Mask, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform,
};
use vy_abi::{fit, sprite};
use vy_dl::{DecodeError, Op, PathCmd};

/// Colour of the placeholder drawn for an `IMAGE` whose resource is not in
/// the cache: never decoded (a display list rendered outside a runtime) or
/// refused (`E_RESOURCE` was logged when `dl_image` ran).
pub const IMAGE_PLACEHOLDER_COLOR: u32 = 0x8080_80FF;
/// Largest canvas side `render` produces, in physical pixels; also the
/// largest side [`RgbaImage::decode_png`] accepts, since what it reads back
/// (goldens, SPEC-12.2.2) is what `render` wrote.
pub const MAX_CANVAS_SIDE_PX: u32 = 16_384;
/// Largest magnitude accepted for a coordinate, size, radius or stroke
/// width, in logical pixels. The canvas is at most 16384 physical pixels, so a
/// larger value cannot be visible; it only serves to overflow the fixed-point
/// arithmetic in the rasterizer. An op carrying a non-finite or larger value
/// is skipped; a `CLIP_PUSH` carrying one clips everything, so the clip stack
/// stays balanced.
pub const MAX_MAGNITUDE: f32 = 16_777_216.0;

/// Work units the rasterizer may spend on one frame on a canvas of up to a
/// million pixels: 64 × 2²⁰ (SPEC-5.3.3). A unit is one pixel written by a
/// plain opaque fill; pixels that go through the raster pipeline (translucent
/// colour, a clip mask, a glyph, an image, a path) cost [`PIPELINE_WEIGHT`]
/// each, and building a clip mask costs [`MASK_WEIGHT`] per pixel of the
/// clip's bounds. Sized so that a legal frame of 2 000 ops at 1080p — a few
/// full-window layers of fills plus text — fits with room to spare, while
/// 65 000 full-screen rectangles at 1280 × 800 (66 G units) are cut off
/// after 64 of them. On larger canvases the budget grows with the area
/// ([`raster_budget_units`]), so a 4K window gets the same 64 layers.
pub const RASTER_BUDGET_UNITS: u64 = 64 << 20;
/// Layers of the whole canvas the budget allows at weight 1:
/// [`RASTER_BUDGET_UNITS`] is this many pixels on a 1024 × 1024 canvas.
pub const RASTER_BUDGET_OVERDRAWS: u64 = 64;
/// Units per pixel for work that runs the raster pipeline rather than a
/// memset: measured at 15–20 × a plain fill in tiny-skia, release and debug.
pub const PIPELINE_WEIGHT: u64 = 16;
/// Units per pixel of a rounded clip's bounds when its mask is built: a
/// zeroed mask, an anti-aliased fill and a multiply by the parent.
pub const MASK_WEIGHT: u64 = 4;
/// Units every op costs besides its pixels, for decoding and setup.
pub const OP_UNITS: u64 = 64;

/// The work budget of one frame on a `width` × `height` canvas (SPEC-5.3.3):
/// [`RASTER_BUDGET_UNITS`], or [`RASTER_BUDGET_OVERDRAWS`] times the canvas
/// area when that is more.
pub fn raster_budget_units(width: u32, height: u32) -> u64 {
    (u64::from(width) * u64::from(height) * RASTER_BUDGET_OVERDRAWS).max(RASTER_BUDGET_UNITS)
}

/// What a frame cost and whether it was finished (SPEC-5.3.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RasterReport {
    /// True when the budget ran out: the ops after `ops_done` were not
    /// drawn, the canvas holds what was drawn before.
    pub truncated: bool,
    /// Ops processed before the list ended or the budget ran out.
    pub ops_done: usize,
    /// Work units charged. For a frame the GPU drew, with a 3D layer that
    /// fits, at the most: how much of the budget is used is not counted out
    /// each frame ([`crate::Renderer::render_gl`]).
    pub units: u64,
    /// The budget the frame had, from [`raster_budget_units`].
    pub budget: u64,
}

impl RasterReport {
    /// True when the GPU's report of a frame with a 3D layer agrees with
    /// the `reference`'s of the same list: the same ops drawn within the
    /// same budget, at no less than they cost.
    pub fn agrees(&self, reference: &RasterReport) -> bool {
        (self.truncated, self.ops_done, self.budget)
            == (reference.truncated, reference.ops_done, reference.budget)
            && (reference.units..=reference.budget).contains(&self.units)
    }
}

/// A rasterized frame.
#[derive(Debug)]
pub struct Rendered {
    /// The pixels.
    pub image: RgbaImage,
    /// What it cost and whether the list was finished.
    pub report: RasterReport,
}

/// True when every value is finite and within [`MAX_MAGNITUDE`].
pub(crate) fn sane(values: &[f32]) -> bool {
    values
        .iter()
        .all(|v| v.is_finite() && v.abs() <= MAX_MAGNITUDE)
}

pub(crate) fn sane_path(cmds: &[PathCmd], stroke_w: f32) -> bool {
    sane(&[stroke_w])
        && cmds.iter().all(|c| match *c {
            PathCmd::MoveTo(x, y) | PathCmd::LineTo(x, y) => sane(&[x, y]),
            PathCmd::QuadTo { ctrl, to } => sane(&[ctrl.0, ctrl.1, to.0, to.1]),
            PathCmd::Close => true,
        })
}

/// Why rendering failed.
#[derive(Debug, PartialEq, Eq)]
pub enum RenderError {
    /// The display list bytes did not decode.
    Decode(DecodeError),
    /// Zero or absurd output size.
    BadSize,
    /// The rasterizer itself failed on the list: a panic in it or in a
    /// library under it, caught by [`crate::Renderer::render`], where the
    /// list is a page's and the process is not.
    Failed(String),
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Decode(e) => write!(f, "display list does not decode: {e:?}"),
            Self::Failed(why) => write!(f, "the rasterizer failed on this display list: {why}"),
            Self::BadSize => {
                write!(
                    f,
                    "output size must be at least 1x1 and at most {0}x{0}",
                    MAX_CANVAS_SIDE_PX
                )
            }
        }
    }
}

impl std::error::Error for RenderError {}

fn color(rgba: u32) -> Color {
    Color::from_rgba8(
        (rgba >> 24) as u8,
        (rgba >> 16) as u8,
        (rgba >> 8) as u8,
        rgba as u8,
    )
}

fn paint(rgba: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(rgba));
    p.anti_alias = true;
    p
}

/// The largest `f32` below one. tiny-skia blends an opaque colour without
/// a mask as "source" (a lerp by coverage) and with a mask as "source
/// over" (coverage pre-scaled), which differ by one unit at anti-aliased
/// edges; a colour with this alpha is not opaque to tiny-skia, so it keeps
/// source over, while the colour it stores is the same `u8` as alpha one
/// gives (`(v × a × 255 + 0.5)` truncates the same, see the tests).
pub const ALPHA_BELOW_ONE: f32 = 1.0 - f32::EPSILON / 2.0;

/// [`paint`] blended as under a clip mask: source over even when opaque.
fn paint_over(rgba: u32) -> Paint<'static> {
    let mut c = color(rgba);
    if c.is_opaque() {
        c.set_alpha(ALPHA_BELOW_ONE);
    }
    let mut p = Paint::default();
    p.set_color(c);
    p.anti_alias = true;
    p
}

/// Rounded rectangle path in logical coordinates, built in `pb` (whose
/// buffers are reused); `None` if degenerate.
pub(crate) fn rounded_rect(
    mut pb: PathBuilder,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
) -> Option<Path> {
    if !(w > 0.0 && h > 0.0) || !x.is_finite() || !y.is_finite() {
        return None;
    }
    let r = radius.max(0.0).min(w / 2.0).min(h / 2.0);
    if r <= 0.0 {
        // The same verbs, points and bounds as `PathBuilder::from_rect`.
        pb.push_rect(Rect::from_xywh(x, y, w, h)?);
        return pb.finish();
    }
    // Cubic approximation of a quarter circle.
    const K: f32 = 0.552_284_8;
    let k = r * K;
    let (l, t, rt, b) = (x, y, x + w, y + h);
    pb.move_to(l + r, t);
    pb.line_to(rt - r, t);
    pb.cubic_to(rt - r + k, t, rt, t + r - k, rt, t + r);
    pb.line_to(rt, b - r);
    pb.cubic_to(rt, b - r + k, rt - r + k, b, rt - r, b);
    pb.line_to(l + r, b);
    pb.cubic_to(l + r - k, b, l, b - r + k, l, b - r);
    pb.line_to(l, t + r);
    pb.cubic_to(l, t + r - k, l + r - k, t, l + r, t);
    pb.close();
    pb.finish()
}

/// `premultiply_u8` of tiny-skia: how `Mask::intersect_path` combines two
/// coverages, reproduced so that a nested rounded clip gives the same bytes
/// as rebuilding the whole stack did.
fn multiply_coverage(a: u8, b: u8) -> u8 {
    let prod = u32::from(a) * u32::from(b) + 128;
    ((prod + (prod >> 8)) >> 8) as u8
}

/// A rectangle of whole pixels on the canvas: columns `x0..x1`, rows `y0..y1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Pixels {
    pub(crate) x0: i32,
    pub(crate) y0: i32,
    pub(crate) x1: i32,
    pub(crate) y1: i32,
}

impl Pixels {
    pub(crate) fn area(&self) -> u64 {
        u64::try_from(self.x1 - self.x0).unwrap_or(0)
            * u64::try_from(self.y1 - self.y0).unwrap_or(0)
    }

    pub(crate) fn contains(&self, o: &Pixels) -> bool {
        o.x0 >= self.x0 && o.y0 >= self.y0 && o.x1 <= self.x1 && o.y1 <= self.y1
    }

    /// Grown by `n` pixels on every side, within a `w` × `h` canvas.
    pub(crate) fn grown(&self, n: i32, w: u32, h: u32) -> Pixels {
        Pixels {
            x0: (self.x0 - n).max(0),
            y0: (self.y0 - n).max(0),
            x1: (self.x1 + n).min(w as i32),
            y1: (self.y1 + n).min(h as i32),
        }
    }

    pub(crate) fn intersect(&self, o: &Pixels) -> Option<Pixels> {
        let p = Pixels {
            x0: self.x0.max(o.x0),
            y0: self.y0.max(o.y0),
            x1: self.x1.min(o.x1),
            y1: self.y1.min(o.y1),
        };
        (p.x1 > p.x0 && p.y1 > p.y0).then_some(p)
    }
}

/// `SCALAR_NEARLY_ZERO` of tiny-skia: a path whose bounds are this thin in
/// either direction is not filled at all.
const NEARLY_ZERO: f32 = 1.0 / 4096.0;

/// The pixel boundary a rectangle edge at `v` physical pixels rounds to in
/// tiny-skia's non-anti-aliased scan converter: 26.6 fixed point, truncated,
/// then rounded half up (`LineEdge::new` and `walk_edges`). A pixel is
/// covered when its centre is inside, except that an edge exactly on a
/// centre rounds up. `v` must already lie within the canvas.
fn pixel_edge(v: f32) -> i32 {
    ((v * 64.0) as i32 + 32) >> 6
}

/// The pixels a non-anti-aliased fill of `r` covers on a `w` × `h` canvas:
/// what a mask built from a plain clip rectangle holds, computed instead of
/// rasterized. `None` when nothing is covered.
pub(crate) fn exact_pixels(r: &Rect, w: u32, h: u32) -> Option<Pixels> {
    if r.width().abs() <= NEARLY_ZERO || r.height().abs() <= NEARLY_ZERO {
        return None;
    }
    // The edge clipper moves edges outside the canvas onto its border
    // before rounding; clamping first does the same.
    let (l, t) = (r.left().max(0.0), r.top().max(0.0));
    let (rt, b) = (r.right().min(w as f32), r.bottom().min(h as f32));
    if !(rt > l && b > t) {
        return None;
    }
    let p = Pixels {
        x0: pixel_edge(l),
        y0: pixel_edge(t),
        x1: pixel_edge(rt),
        y1: pixel_edge(b),
    };
    (p.x1 > p.x0 && p.y1 > p.y0).then_some(p)
}

/// Every pixel an anti-aliased fill of `r` may touch on a `w` × `h` canvas.
fn covering_pixels(r: &Rect, w: u32, h: u32) -> Option<Pixels> {
    let p = Pixels {
        x0: r.left().max(0.0).floor() as i32,
        y0: r.top().max(0.0).floor() as i32,
        x1: r.right().min(w as f32).ceil() as i32,
        y1: r.bottom().min(h as f32).ceil() as i32,
    };
    (p.x1 > p.x0 && p.y1 > p.y0).then_some(p)
}

/// One `CLIP_PUSH` in physical pixels: a rectangle with a corner radius, or
/// nothing at all when the rectangle was degenerate or absurd.
#[derive(Clone, Copy)]
struct ClipShape {
    rect: Option<Rect>,
    radius: f32,
}

/// One level of the clip stack.
struct Level {
    shape: ClipShape,
    /// Analytic intersection of every rectangle up to this level; `None`
    /// when nothing is visible under it.
    rect: Option<Rect>,
    /// The pixels a plain-rectangle clip covers: the mask's contents for a
    /// level without rounded shapes, exactly.
    exact: Option<Pixels>,
    /// Every pixel an op under this clip may touch.
    bounds: Option<Pixels>,
    /// True when this or a lower level has a corner radius: ops under it go
    /// through [`Level::mask`].
    rounded: bool,
    /// The mask, built on first use and kept until the level is popped.
    mask: Option<Mask>,
    /// True once the mask has been built and charged, or only charged in
    /// a dry pass ([`Clip::dry`]), which builds no masks.
    materialized: bool,
    /// True once the mask of a plain level has been paid for, built or
    /// not: ops under a plain clip are drawn without it but charged as if
    /// it had been built at their first use.
    charged: bool,
    /// Where the mask may be non-zero: cleared when the level is popped
    /// and the mask goes back to the pool.
    dirty: Option<Pixels>,
}

/// The frame's work budget.
struct Budget {
    limit: u64,
    used: u64,
}

/// The budget ran out: the op in progress is not drawn.
struct Exhausted;

impl Budget {
    /// Charge `units`; `Err` when they do not fit, in which case nothing is
    /// charged and the caller draws nothing.
    fn charge(&mut self, units: u64) -> Result<(), Exhausted> {
        let after = self.used.saturating_add(units);
        if after > self.limit {
            return Err(Exhausted);
        }
        self.used = after;
        Ok(())
    }

    /// Charge work already done (a text run's glyphs, known only after
    /// shaping); may push past the limit, which stops the next op.
    fn charge_done(&mut self, units: u64) {
        self.used = self.used.saturating_add(units);
    }

    fn exhausted(&self) -> bool {
        self.used >= self.limit
    }
}

/// Clip stack in physical pixels (SPEC-5.2.3, SPEC-6.1.4).
///
/// Plain rectangles are intersected analytically; the pixels they cover
/// are computed with the scan converter's own rounding ([`exact_pixels`]),
/// so their mask is a memset. A rounded shape materializes an anti-aliased
/// mask over its own bounds, multiplied by the parent level's coverage, the
/// way `Mask::intersect_path` would; each level keeps its mask until it is
/// popped, so the cost of a push is at most the shape's area and a pop
/// costs nothing.
struct Clip {
    width: u32,
    height: u32,
    levels: Vec<Level>,
    /// All-zero masks of popped levels, for the next level that needs one.
    pool: Vec<Mask>,
    /// Charge every mask exactly where it would be built, and build none:
    /// the accounting pass of [`crate::Renderer`], which draws nothing.
    dry: bool,
}

impl Clip {
    fn new(width: u32, height: u32, dry: bool) -> Self {
        Self {
            width,
            height,
            levels: Vec::new(),
            pool: Vec::new(),
            dry,
        }
    }

    /// An all-zero mask the size of the canvas.
    fn zeroed_mask(&mut self) -> Option<Mask> {
        self.pool
            .pop()
            .or_else(|| Mask::new(self.width, self.height))
    }

    fn push(&mut self, shape: ClipShape) {
        let (parent_rect, parent_rounded, parent_bounds) = match self.levels.last() {
            None => (None, false, None),
            Some(p) => (Some(p.rect), p.rounded, p.bounds),
        };
        let rect = match (parent_rect, shape.rect) {
            (None, r) => r,
            (Some(Some(p)), Some(r)) => p.intersect(&r),
            _ => None,
        };
        let rounded = shape.radius > 0.0 || parent_rounded;
        let exact = rect.and_then(|r| exact_pixels(&r, self.width, self.height));
        let bounds = if rounded {
            let own = rect.and_then(|r| covering_pixels(&r, self.width, self.height));
            match (own, parent_bounds) {
                (Some(o), Some(p)) if parent_rect.is_some() => o.intersect(&p),
                (o, _) => o,
            }
        } else {
            exact
        };
        self.levels.push(Level {
            shape,
            rect,
            exact,
            bounds,
            rounded,
            mask: None,
            materialized: false,
            charged: false,
            dirty: None,
        });
    }

    fn pop(&mut self) {
        let Some(level) = self.levels.pop() else {
            return;
        };
        if let Some(mut mask) = level.mask {
            if let Some(d) = level.dirty {
                let w = self.width as usize;
                let data = mask.data_mut();
                for y in d.y0..d.y1 {
                    let row = y as usize * w;
                    data[row + d.x0 as usize..row + d.x1 as usize].fill(0);
                }
            }
            self.pool.push(mask);
        }
    }

    /// The current level's mask, when it has been built.
    fn top_mask(&self) -> Option<&Mask> {
        self.top().and_then(|l| l.mask.as_ref())
    }

    /// The current level when it is plain: ops under it are cut to its
    /// pixels and drawn without a mask.
    fn plain_top(&self) -> Option<&Level> {
        self.top().filter(|l| !l.rounded)
    }

    /// Charge the current plain level's mask without building it, once per
    /// level, exactly when [`Clip::mask`] would have built and charged it.
    fn charge_plain(&mut self, budget: &mut Budget) -> Result<(), Exhausted> {
        let Some(level) = self.levels.last_mut() else {
            return Ok(());
        };
        debug_assert!(!level.rounded);
        if level.charged || level.materialized {
            return Ok(());
        }
        if let Some(bounds) = level.bounds {
            budget.charge(bounds.area())?;
        }
        level.charged = true;
        Ok(())
    }

    fn top(&self) -> Option<&Level> {
        self.levels.last()
    }

    /// Pixels an op may touch under the current clip: the whole canvas with
    /// no clip, `None` when the clip hides everything.
    fn bounds(&self) -> Option<Pixels> {
        match self.top() {
            None => Some(Pixels {
                x0: 0,
                y0: 0,
                x1: self.width as i32,
                y1: self.height as i32,
            }),
            Some(level) => level.bounds,
        }
    }

    /// Make sure the current level's mask exists, built and charged on
    /// first use (in a dry pass only charged): `false` without a clip,
    /// `true` when ops draw through [`Clip::top_mask`]. `Err` when the
    /// budget cannot pay for it.
    fn mask(&mut self, budget: &mut Budget) -> Result<bool, Exhausted> {
        let Some(top) = self.levels.len().checked_sub(1) else {
            return Ok(false);
        };
        self.materialize(top, budget)?;
        Ok(true)
    }

    fn materialize(&mut self, k: usize, budget: &mut Budget) -> Result<(), Exhausted> {
        if self.levels[k].materialized {
            return Ok(());
        }
        let (w, h) = (self.width, self.height);
        let Some(bounds) = self.levels[k].bounds else {
            // Nothing visible: an all-zero mask, and nothing is ever drawn
            // through it because callers check `bounds` first.
            if !self.dry {
                self.levels[k].mask = self.zeroed_mask();
            }
            self.levels[k].materialized = true;
            return Ok(());
        };
        if !self.levels[k].rounded {
            if !self.levels[k].charged {
                budget.charge(bounds.area())?;
                self.levels[k].charged = true;
            }
            if self.dry {
                self.levels[k].materialized = true;
                return Ok(());
            }
            let mut mask = self.zeroed_mask().ok_or(Exhausted)?;
            fill_pixels(&mut mask, &bounds, w);
            self.levels[k].mask = Some(mask);
            self.levels[k].materialized = true;
            self.levels[k].dirty = Some(bounds);
            return Ok(());
        }
        // Rounded: this shape's own coverage, multiplied by the parent's
        // (a mask, or an exact rectangle) over every pixel the shape
        // touched, so the result is zero outside the parent too.
        let parent_rounded = k > 0 && self.levels[k - 1].rounded;
        if parent_rounded {
            self.materialize(k - 1, budget)?;
        }
        let shape = self.levels[k].shape;
        let region = shape
            .rect
            .and_then(|r| covering_pixels(&r, w, h))
            .unwrap_or(bounds);
        budget.charge(region.area().saturating_mul(MASK_WEIGHT))?;
        if self.dry {
            self.levels[k].materialized = true;
            return Ok(());
        }
        let mut mask = self.zeroed_mask().ok_or(Exhausted)?;
        match shape.rect {
            Some(r) if shape.radius > 0.0 => {
                if let Some(path) = rounded_rect(
                    PathBuilder::new(),
                    r.x(),
                    r.y(),
                    r.width(),
                    r.height(),
                    shape.radius,
                ) {
                    mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
                }
            }
            Some(r) => {
                if let Some(p) = exact_pixels(&r, w, h) {
                    fill_pixels(&mut mask, &p, w);
                }
            }
            None => {}
        }
        if k > 0 {
            let parent = &self.levels[k - 1];
            if parent_rounded {
                let parent_mask = parent.mask.as_ref().expect("materialized above");
                multiply_within(&mut mask, parent_mask, &region, w);
            } else {
                // A plain parent keeps its exact pixels and nothing else.
                match parent.exact {
                    Some(keep) => keep_within(&mut mask, &keep, &region, w),
                    None => mask.clear(),
                }
            }
        }
        self.levels[k].mask = Some(mask);
        self.levels[k].materialized = true;
        // The fill touches the shape's covering pixels; a pixel of margin
        // costs nothing and keeps the pool's masks zero if it ever did not.
        self.levels[k].dirty = Some(region.grown(1, w, h));
        Ok(())
    }
}

/// Set `p` to full coverage in a `w` pixels wide mask.
fn fill_pixels(mask: &mut Mask, p: &Pixels, w: u32) {
    let data = mask.data_mut();
    let (x0, x1) = (p.x0 as usize, p.x1 as usize);
    for y in p.y0..p.y1 {
        let row = y as usize * w as usize;
        data[row + x0..row + x1].fill(255);
    }
}

/// `child[i] = multiply(child[i], parent[i])` over `region`.
fn multiply_within(child: &mut Mask, parent: &Mask, region: &Pixels, w: u32) {
    let (c, p) = (child.data_mut(), parent.data());
    let (x0, x1) = (region.x0 as usize, region.x1 as usize);
    for y in region.y0..region.y1 {
        let row = y as usize * w as usize;
        for i in row + x0..row + x1 {
            c[i] = multiply_coverage(c[i], p[i]);
        }
    }
}

/// Zero every pixel of `region` that is outside `keep`.
fn keep_within(mask: &mut Mask, keep: &Pixels, region: &Pixels, w: u32) {
    let data = mask.data_mut();
    let (x0, x1) = (region.x0 as usize, region.x1 as usize);
    for y in region.y0..region.y1 {
        let row = y as usize * w as usize;
        if y < keep.y0 || y >= keep.y1 {
            data[row + x0..row + x1].fill(0);
            continue;
        }
        let (kx0, kx1) = (keep.x0 as usize, keep.x1 as usize);
        if x0 < kx0 {
            data[row + x0..row + kx0.min(x1)].fill(0);
        }
        if x1 > kx1 {
            data[row + kx1.max(x0)..row + x1].fill(0);
        }
    }
}

/// Where a [`Canvas`] gets the glyphs of a `TEXT` op.
pub(crate) enum TextSource<'a> {
    /// Shaped and rasterized here, as the reference does it.
    Engine(&'a mut TextEngine),
    /// Resolved before the pass, one entry per op ([`crate::Renderer`]):
    /// the band threads share them and need no engine.
    Resolved(&'a [Option<TextOp>], &'a [SwashImage]),
}

/// A `TEXT` op resolved to positioned glyphs before a pass: its run and
/// the colour of its style. `None` in [`TextSource::Resolved`] is a style
/// id that names no style, which draws and costs nothing.
#[derive(Clone)]
pub(crate) struct TextOp {
    pub(crate) run: std::sync::Arc<ResolvedRun>,
    pub(crate) color: u32,
}

/// The glyphs of a laid-out text run at one origin and scale, as
/// [`TextEngine::rasterize`] hands them to the reference: physical
/// positions and an index into the image table.
pub(crate) struct ResolvedRun {
    pub(crate) glyphs: Vec<PlacedGlyph>,
    /// Union of the glyph boxes, unclipped; `None` without glyphs.
    pub(crate) bounds: Option<Pixels>,
    /// Sum of the glyph boxes' areas: what the budget charges for them.
    pub(crate) px: u64,
    /// Where the GL path's atlas holds these glyphs (`gl` feature): the
    /// atlas's generation and a position per glyph, so a run drawn again
    /// costs one lookup, not one per glyph.
    #[cfg(feature = "gpu")]
    pub(crate) atlas: std::sync::Mutex<(u64, AtlasSpots)>,
}

/// The atlas position of every glyph of a run (see `ResolvedRun::atlas`).
#[cfg(feature = "gpu")]
pub(crate) type AtlasSpots = std::sync::Arc<[(i32, i32)]>;

/// One glyph of a [`ResolvedRun`].
#[derive(Clone, Copy)]
pub(crate) struct PlacedGlyph {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) image: u32,
}

/// What one pass over the list does besides the reference's drawing.
///
/// The reference ([`render`]) draws everything, charges the budget and
/// restricts nothing. [`crate::Renderer`] first runs a dry pass (charges
/// and footprints, no pixels), then draws regions of the canvas – bands
/// on threads, or the damage since the last frame – with the budget off,
/// each on a pixmap of the whole canvas's size so that every tiny-skia
/// call is the reference's call; what vy-render fills itself is cut to
/// the region.
struct Canvas<'a> {
    pixmap: Pixmap,
    scale: f32,
    clip: Clip,
    budget: Budget,
    text: TextSource<'a>,
    images: &'a ImageCache,
    /// Buffers of the last path, reused by the next.
    builder: PathBuilder,
    /// One row of a whole-pixel fill, reused.
    row: Vec<u8>,
    /// Source columns of an image's pixels, reused.
    columns: Vec<usize>,
    /// False in the dry pass: charge and measure, draw nothing.
    draw: bool,
    /// The pixels this pass is for; the whole canvas for the reference.
    region: Pixels,
    /// Index of the op being drawn (for [`TextSource::Resolved`]).
    op: usize,
    /// Every pixel the op being drawn may change, set by the op methods:
    /// what the dry pass records for the band and damage passes.
    footprint: Option<Pixels>,
}

/// Where an image lands on the canvas, in physical pixels: the drawn region
/// (the whole scaled image, which may overflow the destination under
/// `cover` or underfill it under `contain`) and the destination rectangle
/// that clips it.
pub(crate) struct Placement {
    /// Left of the scaled image.
    pub(crate) rx: f32,
    /// Top of the scaled image.
    pub(crate) ry: f32,
    /// Physical pixels per source pixel, horizontally.
    pub(crate) kx: f32,
    /// Physical pixels per source pixel, vertically.
    pub(crate) ky: f32,
    /// Pixel columns to fill: `px0..px1`.
    pub(crate) px0: i32,
    /// See `px0`.
    pub(crate) px1: i32,
    /// Pixel rows to fill: `py0..py1`.
    pub(crate) py0: i32,
    /// See `py0`.
    pub(crate) py1: i32,
}

impl Placement {
    fn area(&self) -> u64 {
        u64::try_from(self.px1 - self.px0).unwrap_or(0)
            * u64::try_from(self.py1 - self.py0).unwrap_or(0)
    }
}

/// The pixels an op draws from: all of an image for `IMAGE`, the source
/// rectangle for `SPRITE`, read in order or mirrored (SPEC-D.3.3). Columns
/// and rows are counted within the part.
pub(crate) struct Source<'a> {
    pub(crate) img: &'a RgbaImage,
    /// Left of the part in the image.
    pub(crate) x0: u32,
    /// Top of the part in the image.
    pub(crate) y0: u32,
    /// Width of the part, at least 1.
    pub(crate) w: u32,
    /// Height of the part, at least 1.
    pub(crate) h: u32,
    /// Column `i` of the part is image column `x0 + w - 1 - i`.
    pub(crate) mirror_x: bool,
    /// Row `j` of the part is image row `y0 + h - 1 - j`.
    pub(crate) mirror_y: bool,
}

impl<'a> Source<'a> {
    pub(crate) fn whole(img: &'a RgbaImage) -> Self {
        Self {
            img,
            x0: 0,
            y0: 0,
            w: img.width,
            h: img.height,
            mirror_x: false,
            mirror_y: false,
        }
    }

    /// The source rectangle `src` (left, top, width, height) of `img`
    /// under `flags`, or `None` for what `dl_sprite` would have refused:
    /// an empty rectangle, one reaching outside the image, or a flag bit
    /// that means nothing. Whoever draws asks here and draws nothing on
    /// `None` (SPEC-D.3.4): the list is the tab process's word, the image
    /// is what this process holds.
    pub(crate) fn part(img: &'a RgbaImage, src: [u16; 4], flags: u8) -> Option<Self> {
        let [x0, y0, w, h] = src.map(u32::from);
        let flags = i32::from(flags);
        if flags & !sprite::KNOWN != 0
            || w == 0
            || h == 0
            || x0 + w > img.width
            || y0 + h > img.height
        {
            return None;
        }
        Some(Self {
            img,
            x0,
            y0,
            w,
            h,
            mirror_x: flags & sprite::MIRROR_X != 0,
            mirror_y: flags & sprite::MIRROR_Y != 0,
        })
    }

    /// The image's pixels behind row `j` of the part, `j < h`.
    #[inline]
    fn row(&self, j: usize) -> &'a [u8] {
        let j = if self.mirror_y {
            self.h as usize - 1 - j
        } else {
            j
        };
        let stride = self.img.width as usize * 4;
        &self.img.data[(self.y0 as usize + j) * stride..][..stride]
    }

    /// The image column of column `i` of the part, `i < w`.
    #[inline]
    fn column(&self, i: usize) -> usize {
        self.x0 as usize
            + if self.mirror_x {
                self.w as usize - 1 - i
            } else {
                i
            }
    }
}

/// Where a `SPRITE` lands, in the integers of SPEC-D.3.2: its edges in
/// sixteenths of a physical pixel and the pixels of the canvas whose
/// centres lie within them. Which source pixel a pixel takes is a
/// quotient of integers, so the CPU and a shader cannot disagree about
/// it, and two tiles side by side share the very edge between them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SpritePlace {
    /// Left, right, top and bottom edge, in sixteenths.
    l: i64,
    r: i64,
    t: i64,
    b: i64,
    /// Pixel columns `px0..px1` on the canvas.
    pub(crate) px0: i32,
    /// See `px0`.
    pub(crate) px1: i32,
    /// Pixel rows `py0..py1` on the canvas.
    pub(crate) py0: i32,
    /// See `py0`.
    pub(crate) py1: i32,
}

/// One axis of a sprite as a shader walks it from pixel `from`: pixel
/// `from + k` takes index `first + (rest + k * step) / span` of the source
/// rectangle, in integers ([`SpritePlace::walk_x`]).
#[cfg(any(test, feature = "gpu"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SpriteWalk {
    pub(crate) first: i64,
    pub(crate) rest: i64,
    pub(crate) step: i64,
    pub(crate) span: i64,
}

impl SpritePlace {
    /// An edge in sixteenths of a physical pixel: to the nearest, halves
    /// up. `None` for one that is no number, or so far off that the
    /// arithmetic after it would not fit.
    fn sixteenths(v: f32) -> Option<i64> {
        const FAR: f32 = vy_abi::sprite::MAX_EDGE;
        (v.is_finite() && v.abs() <= FAR).then(|| (f64::from(v) * 16.0 + 0.5).floor() as i64)
    }

    /// The destination `(x, y, w, h)` at scale `s` on a `cw` × `ch`
    /// canvas; `None` when no pixel's centre lies in it.
    pub(crate) fn new(x: f32, y: f32, w: f32, h: f32, s: f32, cw: u32, ch: u32) -> Option<Self> {
        // In `f32` and in this order, as the rule has it: a tile whose `x`
        // is its neighbour's `x + w` gets the same number for the edge
        // between them, whatever the scale.
        let (l, r) = (Self::sixteenths(x * s)?, Self::sixteenths((x + w) * s)?);
        let (t, b) = (Self::sixteenths(y * s)?, Self::sixteenths((y + h) * s)?);
        if r <= l || b <= t {
            return None;
        }
        // The first pixel whose centre, 16 px + 8, is at or past an edge.
        let first =
            |edge: i64, side: u32| (edge + 7).div_euclid(16).clamp(0, i64::from(side)) as i32;
        let (px0, px1) = (first(l, cw), first(r, cw));
        let (py0, py1) = (first(t, ch), first(b, ch));
        (px1 > px0 && py1 > py0).then_some(Self {
            l,
            r,
            t,
            b,
            px0,
            px1,
            py0,
            py1,
        })
    }

    /// The pixels it covers.
    pub(crate) fn pixels(&self) -> Pixels {
        Pixels {
            x0: self.px0,
            y0: self.py0,
            x1: self.px1,
            y1: self.py1,
        }
    }

    /// The column of a source rectangle `sw` wide that pixel column `px`
    /// takes, `px0 <= px < px1`: at least 0 and less than `sw`, as the
    /// centre lies at or past the left edge and before the right one.
    #[inline]
    pub(crate) fn column(&self, px: i32, sw: u32) -> usize {
        ((16 * i64::from(px) + 8 - self.l) * i64::from(sw) / (self.r - self.l)) as usize
    }

    /// The row of a source rectangle `sh` high that pixel row `py` takes.
    #[inline]
    pub(crate) fn row(&self, py: i32, sh: u32) -> usize {
        ((16 * i64::from(py) + 8 - self.t) * i64::from(sh) / (self.b - self.t)) as usize
    }

    /// [`SpritePlace::column`] from pixel column `from` on, as a quotient
    /// and what is left of it.
    #[cfg(any(test, feature = "gpu"))]
    pub(crate) fn walk_x(&self, from: i32, sw: u32) -> SpriteWalk {
        Self::walk(16 * i64::from(from) + 8 - self.l, self.r - self.l, sw)
    }

    /// [`SpritePlace::row`] from pixel row `from` on.
    #[cfg(any(test, feature = "gpu"))]
    pub(crate) fn walk_y(&self, from: i32, sh: u32) -> SpriteWalk {
        Self::walk(16 * i64::from(from) + 8 - self.t, self.b - self.t, sh)
    }

    #[cfg(any(test, feature = "gpu"))]
    fn walk(offset: i64, span: i64, n: u32) -> SpriteWalk {
        let at = offset * i64::from(n);
        SpriteWalk {
            first: at.div_euclid(span),
            rest: at.rem_euclid(span),
            step: 16 * i64::from(n),
            span,
        }
    }
}

/// Fit a `iw` × `ih` image into the physical rectangle `(dx, dy, dw, dh)`
/// (SPEC-5.2.3: 0 cover, 1 contain, 2 stretch), limited to a `cw` × `ch`
/// canvas. `None` when nothing is visible or `fit` is unknown.
#[allow(clippy::too_many_arguments)]
pub(crate) fn place(
    fit_mode: u8,
    iw: u32,
    ih: u32,
    dx: f32,
    dy: f32,
    dw: f32,
    dh: f32,
    cw: u32,
    ch: u32,
) -> Option<Placement> {
    if iw == 0 || ih == 0 || !(dw > 0.0 && dh > 0.0) {
        return None;
    }
    let (iw, ih) = (iw as f32, ih as f32);
    let (sx, sy) = (dw / iw, dh / ih);
    let (kx, ky) = match i32::from(fit_mode) {
        fit::COVER => {
            let k = sx.max(sy);
            (k, k)
        }
        fit::CONTAIN => {
            let k = sx.min(sy);
            (k, k)
        }
        fit::STRETCH => (sx, sy),
        _ => return None,
    };
    // An axis whose drawn extent comes out within rounding of the
    // destination spans it exactly: both axes for `stretch`, and for
    // `cover` and `contain` the axis the scale comes from, or both when the
    // image has the box's shape. `iw * k` in `f32` can come out a hair
    // short of `dw`, and the region drawn then began a hair inside `dx`:
    // with that edge on a pixel centre the first column was lost, and two
    // stretched images side by side showed a seam (granskning 0029:9,
    // 0031:1). Rounding is eight units in the last place of the extent, and
    // at least a thousandth of a pixel: no margin that small is meant.
    let span = |d: f32, len: f32, n: f32, k: f32| {
        let r = n * k;
        if (len - r).abs() <= (len * 8.0 * f32::EPSILON).max(1.0 / 1024.0) {
            (d, len)
        } else {
            (d + (len - r) / 2.0, r)
        }
    };
    let (rx, rw) = span(dx, dw, iw, kx);
    let (ry, rh) = span(dy, dh, ih, ky);
    // Visible span: destination ∩ drawn region ∩ canvas. A pixel is filled
    // when its centre lies in the half-open span.
    let x0 = dx.max(rx).max(0.0);
    let y0 = dy.max(ry).max(0.0);
    let x1 = (dx + dw).min(rx + rw).min(cw as f32);
    let y1 = (dy + dh).min(ry + rh).min(ch as f32);
    if !(x1 > x0 && y1 > y0) {
        return None;
    }
    let px0 = (x0 - 0.5).ceil() as i32;
    let py0 = (y0 - 0.5).ceil() as i32;
    let px1 = (x1 - 0.5).ceil() as i32;
    let py1 = (y1 - 0.5).ceil() as i32;
    if px1 <= px0 || py1 <= py0 {
        return None;
    }
    Some(Placement {
        rx,
        ry,
        kx,
        ky,
        px0,
        px1,
        py0,
        py1,
    })
}

/// `1 / 255` as tiny-skia's high-precision pipeline loads a channel.
const INV_255: f32 = 1.0 / 255.0;

/// `v.round_ties_even() as u8` for `0 ≤ v ≤ 255`, as tiny-skia stores a
/// channel (`cvtps2dq` on x86_64, `vcvtnq` on AArch64: nearest, half to
/// even). Adding 2²³ leaves no fraction bits, so the add itself rounds
/// that way (IEEE 754 default rounding) and the subtraction is exact; this
/// is two instructions where `round_ties_even` is a libm call on x86_64
/// without SSE4.1.
#[inline]
fn round_even_u8(v: f32) -> u8 {
    const TWO_23: f32 = 8_388_608.0;
    ((v + TWO_23) - TWO_23) as u8
}

/// Source over of one premultiplied pixel `s` onto `d` through clip-mask
/// coverage `m` (255 without a mask), with exactly the arithmetic of
/// tiny-skia's high-precision pipeline, which `draw_pixmap` always runs
/// (a pattern shader gathers): channels loaded as `v × (1/255)`, the mask
/// as `m / 255`, `d × (1 − sa) + s`, clamped to 0..1, × 255 and rounded
/// half to even. `m = 0` leaves the pixel as it is, as the pipeline skips
/// it. A transparent source leaves it too, and an opaque one under full
/// coverage replaces it; the exhaustive test against `draw_pixmap` covers
/// both shortcuts.
#[inline]
fn over_highp(d: &mut [u8], s: [u8; 4], m: u8) {
    if m == 0 || s == [0; 4] {
        return;
    }
    if m == 255 && s[3] == 255 {
        d[..4].copy_from_slice(&s);
        return;
    }
    let mut sf = [
        f32::from(s[0]) * INV_255,
        f32::from(s[1]) * INV_255,
        f32::from(s[2]) * INV_255,
        f32::from(s[3]) * INV_255,
    ];
    if m != 255 {
        let c = f32::from(m) / 255.0;
        for v in &mut sf {
            *v *= c;
        }
    }
    let inv = 1.0 - sf[3];
    for i in 0..4 {
        let out = f32::from(d[i]) * INV_255 * inv + sf[i];
        d[i] = round_even_u8(out.clamp(0.0, 1.0) * 255.0);
    }
}

/// The premultiplied colour tiny-skia's low-precision pipeline fills with
/// (`push_uniform_color`): the colour as floats, premultiplied, × 255 + 0.5
/// truncated.
fn uniform_u16(rgba: u32) -> [u16; 4] {
    let c = color(rgba).premultiply();
    let q = |v: f32| (v * 255.0 + 0.5) as u16;
    [q(c.red()), q(c.green()), q(c.blue()), q(c.alpha())]
}

/// Fill whole pixels `p` with `rgba` as tiny-skia does a rectangle that
/// covers them fully: the colour itself when opaque (one row built in
/// `row`, then copied, so it is a memcpy in any build), otherwise its
/// low-precision source over, `s + (d × (255 − sa) + 255) >> 8`.
fn fill_whole_pixels(pixmap: &mut Pixmap, row: &mut Vec<u8>, p: &Pixels, rgba: u32) {
    let w = pixmap.width() as usize;
    let data = pixmap.data_mut();
    let [r, g, b, a] = uniform_u16(rgba);
    let (x0, x1) = (p.x0 as usize * 4, p.x1 as usize * 4);
    if a == 255 {
        let px = [r as u8, g as u8, b as u8, 255];
        row.clear();
        row.extend(px.iter().copied().cycle().take(x1 - x0));
        for y in p.y0..p.y1 {
            let at = y as usize * w * 4;
            data[at + x0..at + x1].copy_from_slice(row);
        }
        return;
    }
    let inv = 255 - a;
    let over = |s: u16, d: u8| (s + ((u16::from(d) * inv + 255) >> 8)) as u8;
    for y in p.y0..p.y1 {
        let at = y as usize * w * 4;
        for d in data[at + x0..at + x1].chunks_exact_mut(4) {
            d[0] = over(r, d[0]);
            d[1] = over(g, d[1]);
            d[2] = over(b, d[2]);
            d[3] = over(a, d[3]);
        }
    }
}

/// The whole pixels `r` covers when every edge lies on a pixel boundary,
/// limited to a `w` × `h` canvas: what an anti-aliased fill of it covers
/// fully, and nothing else. `None` for a rectangle with an edge between
/// pixels, or nothing on the canvas.
fn whole_pixels(r: &Rect, w: u32, h: u32) -> Option<Pixels> {
    let edges = [r.left(), r.top(), r.right(), r.bottom()];
    if edges.iter().any(|e| e.fract() != 0.0) {
        return None;
    }
    let p = Pixels {
        x0: (r.left().max(0.0)) as i32,
        y0: (r.top().max(0.0)) as i32,
        x1: (r.right().min(w as f32)) as i32,
        y1: (r.bottom().min(h as f32)) as i32,
    };
    (p.x1 > p.x0 && p.y1 > p.y0).then_some(p)
}

/// Length of a path's control polygon in logical pixels: what a stroke
/// costs, roughly, times its width.
fn polyline_length(cmds: &[PathCmd]) -> f32 {
    let mut len = 0.0f32;
    let mut start = (0.0f32, 0.0f32);
    let mut at = start;
    let mut step = |from: (f32, f32), to: (f32, f32)| {
        len += ((to.0 - from.0).powi(2) + (to.1 - from.1).powi(2)).sqrt();
    };
    for c in cmds {
        match *c {
            PathCmd::MoveTo(x, y) => {
                start = (x, y);
                at = start;
            }
            PathCmd::LineTo(x, y) => {
                step(at, (x, y));
                at = (x, y);
            }
            PathCmd::QuadTo { ctrl, to } => {
                step(at, ctrl);
                step(ctrl, to);
                at = to;
            }
            PathCmd::Close => {
                step(at, start);
                at = start;
            }
        }
    }
    len
}

/// How an op under the current clip reaches the canvas.
enum Through {
    /// No clip: anywhere on the canvas.
    Canvas,
    /// A plain clip, already charged: within these pixels, no mask.
    Pixels(Pixels),
    /// Through the current level's mask, built and charged
    /// ([`Clip::top_mask`]).
    Mask,
}

impl Canvas<'_> {
    fn transform(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }

    /// The op's pixel bounds on the canvas under the clip, from a logical
    /// rectangle; `None` when nothing of it can be visible.
    fn visible(&self, x: f32, y: f32, w: f32, h: f32) -> Option<Pixels> {
        let s = self.scale;
        let r = Rect::from_xywh(x * s, y * s, (w * s).max(0.0), (h * s).max(0.0))?;
        let own = covering_pixels(&r, self.pixmap.width(), self.pixmap.height())?;
        own.intersect(&self.clip.bounds()?)
    }

    /// How an op that touches at most `own` reaches the canvas: directly
    /// without a clip; cut to a plain clip's pixels (charged as its mask)
    /// when `cut` says the op can be cut there, or when it lies within
    /// them; otherwise through the mask, built and charged on first use.
    fn through(&mut self, own: Option<Pixels>, cut: bool) -> Result<Through, Exhausted> {
        let Some(top) = self.clip.top() else {
            return Ok(Through::Canvas);
        };
        if let (Some(level), Some(bounds)) = (self.clip.plain_top(), top.bounds) {
            debug_assert!(level.exact == level.bounds);
            if cut || own.is_some_and(|o| bounds.contains(&o)) {
                self.clip.charge_plain(&mut self.budget)?;
                return Ok(Through::Pixels(bounds));
            }
        }
        if self.clip.mask(&mut self.budget)? {
            Ok(Through::Mask)
        } else {
            Ok(Through::Canvas)
        }
    }

    /// Fill a path already in physical pixels with `paint` through `mask`,
    /// then keep its buffers for the next path.
    fn fill_physical(&mut self, path: Path, paint: &Paint<'_>, mask: Option<&Mask>) {
        if self.draw {
            self.pixmap
                .fill_path(&path, paint, FillRule::Winding, Transform::identity(), mask);
        }
        self.builder = path.clear();
    }

    /// Fill a path already in physical pixels with `paint` through the
    /// current level's mask, then keep its buffers.
    fn fill_masked(&mut self, path: Path, paint: &Paint<'_>) {
        if self.draw {
            self.pixmap.fill_path(
                &path,
                paint,
                FillRule::Winding,
                Transform::identity(),
                self.clip.top_mask(),
            );
        }
        self.builder = path.clear();
    }

    /// [`fill_whole_pixels`] within the pass's region.
    fn fill_whole(&mut self, p: &Pixels, rgba: u32) {
        if !self.draw {
            return;
        }
        if let Some(p) = p.intersect(&self.region) {
            fill_whole_pixels(&mut self.pixmap, &mut self.row, &p, rgba);
        }
    }

    /// Fill a logical-coordinate path through the clip, charging `area`
    /// physical pixels at the pipeline weight (or at 1 when the fill is an
    /// opaque memset: no clip, opaque colour). The path is scaled here the
    /// way `fill_path` scales it (`Path::transform`), so the edges land on
    /// the same values.
    fn fill(&mut self, path: Path, rgba: u32, area: u64) -> Result<(), Exhausted> {
        let plain = self.clip.top().is_none() && rgba & 0xFF == 0xFF;
        let weight = if plain { 1 } else { PIPELINE_WEIGHT };
        self.budget.charge(area.saturating_mul(weight))?;
        let t = self.transform();
        let Some(path) = path.transform(t) else {
            return Ok(());
        };
        let own = covering_pixels(&path.bounds(), self.pixmap.width(), self.pixmap.height());
        match self.through(own, false)? {
            Through::Canvas => self.fill_physical(path, &paint(rgba), None),
            Through::Pixels(_) => self.fill_physical(path, &paint_over(rgba), None),
            Through::Mask => self.fill_masked(path, &paint(rgba)),
        }
        Ok(())
    }

    /// The path builder, empty, to build one path with; whoever draws the
    /// path gives its memory back (`Path::clear`). What stays behind until
    /// then is a new builder and not `PathBuilder::default()`: the derived
    /// default does not begin a path with the `moveTo` that
    /// `PathBuilder::new()` does. So after something that was built and
    /// not drawn (a path off the canvas, a path of one point, a rounded
    /// rectangle with no width or height) the next path that began with a
    /// line or a curve had no first point: tiny-skia's stroker and edge
    /// builder stopped on it, and the pass that measures each op for the
    /// window's fast path measured it short. The M3 rasterizer and the GL
    /// path build every path from `PathBuilder::new()`: such a path
    /// begins at (0, 0), here too.
    fn take_builder(&mut self) -> PathBuilder {
        std::mem::replace(&mut self.builder, PathBuilder::new())
    }

    fn stroke(&mut self, path: &Path, rgba: u32, width: f32, units: u64) -> Result<(), Exhausted> {
        self.budget.charge(units)?;
        let t = self.transform();
        let stroke = Stroke {
            width: width.max(0.0),
            ..Stroke::default()
        };
        // A stroke reaches past its bounds by its joins, so it is never
        // cut: under a clip it goes through the mask.
        let masked = self.clip.mask(&mut self.budget)?;
        if self.draw {
            let mask = if masked { self.clip.top_mask() } else { None };
            self.pixmap
                .stroke_path(path, &paint(rgba), &stroke, t, mask);
        }
        Ok(())
    }

    fn rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        rgba: u32,
    ) -> Result<(), Exhausted> {
        let Some(visible) = self.visible(x, y, w, h) else {
            return Ok(());
        };
        self.footprint = Some(visible);
        if radius <= 0.0 {
            return self.plain_rect(x, y, w, h, rgba, &visible);
        }
        let builder = self.take_builder();
        if let Some(path) = rounded_rect(builder, x, y, w, h, radius) {
            self.fill(path, rgba, visible.area())?;
        }
        Ok(())
    }

    /// A plain rectangle. Under a clip it is first cut to the clip's pixel
    /// bounds, where the mask is zero anyway, so the fill touches only
    /// pixels that can change. A rectangle on whole pixels is filled here
    /// ([`fill_whole_pixels`]); otherwise tiny-skia fills it, through the
    /// mask of a rounded clip, or blended as through one under a plain clip
    /// ([`paint_over`]), because a masked and an unmasked opaque fill
    /// differ by a unit at anti-aliased edges and the goldens are the
    /// masked bytes.
    fn plain_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rgba: u32,
        visible: &Pixels,
    ) -> Result<(), Exhausted> {
        // The corners are scaled as a transformed logical path would have
        // them, so the edges land on the same sub-pixel values as before.
        let s = self.scale;
        let Some(r) = Rect::from_ltrb(x * s, y * s, (x + w) * s, (y + h) * s) else {
            return Ok(());
        };
        let (cw, ch) = (self.pixmap.width(), self.pixmap.height());
        let opaque = rgba & 0xFF == 0xFF;
        if self.clip.top().is_none() {
            let weight = if opaque { 1 } else { PIPELINE_WEIGHT };
            self.budget.charge(visible.area().saturating_mul(weight))?;
            if let Some(p) = whole_pixels(&r, cw, ch) {
                self.fill_whole(&p, rgba);
                return Ok(());
            }
            let mut pb = self.take_builder();
            pb.push_rect(r);
            if let Some(path) = pb.finish() {
                self.fill_physical(path, &paint(rgba), None);
            }
            return Ok(());
        }
        let Some(bounds) = self.clip.bounds() else {
            return Ok(());
        };
        let Some(c) = Rect::from_ltrb(
            r.left().max(bounds.x0 as f32),
            r.top().max(bounds.y0 as f32),
            r.right().min(bounds.x1 as f32),
            r.bottom().min(bounds.y1 as f32),
        )
        .filter(|c| c.width() > 0.0 && c.height() > 0.0) else {
            return Ok(());
        };
        self.budget
            .charge(visible.area().saturating_mul(PIPELINE_WEIGHT))?;
        let mut pb = self.take_builder();
        pb.push_rect(c);
        let Some(path) = pb.finish() else {
            return Ok(());
        };
        if let Through::Mask = self.through(None, true)? {
            self.fill_masked(path, &paint(rgba));
            return Ok(());
        }
        // Cut to a plain clip's pixels (there is a clip, so never `Canvas`).
        match whole_pixels(&c, cw, ch) {
            Some(p) => {
                self.fill_whole(&p, rgba);
                self.builder = path.clear();
            }
            None => self.fill_physical(path, &paint_over(rgba), None),
        }
        Ok(())
    }

    fn path(&mut self, cmds: &[PathCmd], rgba: u32, stroke_w: f32) -> Result<(), Exhausted> {
        let mut pb = self.take_builder();
        for c in cmds {
            match *c {
                PathCmd::MoveTo(x, y) => pb.move_to(x, y),
                PathCmd::LineTo(x, y) => pb.line_to(x, y),
                PathCmd::QuadTo { ctrl, to } => pb.quad_to(ctrl.0, ctrl.1, to.0, to.1),
                PathCmd::Close => pb.close(),
            }
        }
        let Some(path) = pb.finish() else {
            return Ok(());
        };
        let setup = (cmds.len() as u64).saturating_mul(16);
        let b = path.bounds();
        let s = self.scale;
        if stroke_w > 0.0 {
            // A stroke touches about its length times its width; its
            // bounding box says little about a long thin line.
            let pad = stroke_w;
            let Some(visible) = self.visible(
                b.left() - pad,
                b.top() - pad,
                b.width() + 2.0 * pad,
                b.height() + 2.0 * pad,
            ) else {
                return Ok(());
            };
            // What it may change reaches further: a miter join (limit 4)
            // ends up to twice the width from its vertex, and the
            // anti-aliasing (or a hairline) a pixel beyond.
            let (cw, ch) = (self.pixmap.width(), self.pixmap.height());
            let reach = 2.0 * stroke_w;
            self.footprint = self
                .visible(
                    b.left() - reach,
                    b.top() - reach,
                    b.width() + 2.0 * reach,
                    b.height() + 2.0 * reach,
                )
                .map(|p| p.grown(2, cw, ch))
                .and_then(|p| p.intersect(&self.clip.bounds()?));
            let swept = (polyline_length(cmds) * s) as u64 * ((stroke_w * s).max(1.0) as u64);
            let units = swept
                .min(visible.area())
                .saturating_mul(PIPELINE_WEIGHT)
                .saturating_add(setup);
            let stroked = self.stroke(&path, rgba, stroke_w, units);
            self.builder = path.clear();
            stroked
        } else {
            let Some(visible) = self.visible(b.left(), b.top(), b.width(), b.height()) else {
                return Ok(());
            };
            self.footprint = Some(visible);
            self.budget.charge(setup)?;
            self.fill(path, rgba, visible.area())
        }
    }

    fn image(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: u16,
        fit_mode: u8,
    ) -> Result<(), Exhausted> {
        let images = self.images;
        let Ok(img) = images.get(resource_id) else {
            return self.rect(x, y, w, h, 0.0, IMAGE_PLACEHOLDER_COLOR);
        };
        let Some(visible) = self.visible(x, y, w, h) else {
            return Ok(());
        };
        self.footprint = Some(visible);
        let s = self.scale;
        let (cw, ch) = (self.pixmap.width(), self.pixmap.height());
        let Some(p) = place(
            fit_mode,
            img.width,
            img.height,
            x * s,
            y * s,
            w * s,
            h * s,
            cw,
            ch,
        ) else {
            return Ok(());
        };
        self.budget
            .charge(p.area().saturating_mul(PIPELINE_WEIGHT))?;
        let all = Pixels {
            x0: p.px0,
            y0: p.py0,
            x1: p.px1,
            y1: p.py1,
        };
        // Nearest-neighbour sampling in integer and IEEE-754 arithmetic, so
        // the same list gives the same pixels on every machine
        // (SPEC-2.1.5).
        let (iw, ih) = (i64::from(img.width), i64::from(img.height));
        self.composite(
            &Source::whole(img),
            all,
            |px| (((px as f32 + 0.5 - p.rx) / p.kx).floor() as i64).clamp(0, iw - 1) as usize,
            |py| (((py as f32 + 0.5 - p.ry) / p.ky).floor() as i64).clamp(0, ih - 1) as usize,
        )
    }

    /// `SPRITE`: the source rectangle over the destination, each pixel
    /// from the one source pixel SPEC-D.3.2 gives it. One that cannot be
    /// drawn (no decoded image behind the id, a rectangle outside it,
    /// unknown flags) draws nothing, fetches no pixel and leaves no
    /// footprint (SPEC-D.3.4).
    #[allow(clippy::too_many_arguments)]
    fn sprite(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: u16,
        src: [u16; 4],
        flags: u8,
    ) -> Result<(), Exhausted> {
        let images = self.images;
        let Ok(img) = images.get(resource_id) else {
            return Ok(());
        };
        let Some(source) = Source::part(img, src, flags) else {
            return Ok(());
        };
        let (cw, ch) = (self.pixmap.width(), self.pixmap.height());
        let Some(p) = SpritePlace::new(x, y, w, h, self.scale, cw, ch) else {
            return Ok(());
        };
        let all = p.pixels();
        let Some(visible) = self.clip.bounds().and_then(|b| all.intersect(&b)) else {
            return Ok(());
        };
        self.footprint = Some(visible);
        // What an `IMAGE` over the same pixels costs (SPEC-5.3.3).
        self.budget
            .charge(all.area().saturating_mul(PIPELINE_WEIGHT))?;
        self.composite(
            &source,
            all,
            |px| p.column(px, source.w),
            |py| p.row(py, source.h),
        )
    }

    /// `PICTURE`: the source rectangle over the destination, filtered
    /// (SPEC-L.35). One that cannot be drawn draws nothing, fetches no
    /// pixel and leaves no footprint (SPEC-L.34.4).
    #[allow(clippy::too_many_arguments)]
    fn picture(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: u16,
        src: [u16; 4],
        tint: u32,
    ) -> Result<(), Exhausted> {
        let images = self.images;
        let Ok(img) = images.get(resource_id) else {
            return Ok(());
        };
        if Source::part(img, src, 0).is_none() {
            return Ok(());
        }
        let (cw, ch) = (self.pixmap.width(), self.pixmap.height());
        let Some(p) = PicturePlace::new(x, y, w, h, self.scale, cw, ch) else {
            return Ok(());
        };
        let Some(visible) = self.clip.bounds().and_then(|b| p.on.intersect(&b)) else {
            return Ok(());
        };
        self.footprint = Some(visible);
        // What is kept from the frame before does not change what this one
        // costs (SPEC-L.35.5).
        self.budget.charge(p.units(src, PIPELINE_WEIGHT))?;
        let (region, masked) = match self.through(None, true)? {
            Through::Canvas => (Some(p.on), false),
            Through::Pixels(b) => (p.on.intersect(&b), false),
            Through::Mask => (Some(p.on), true),
        };
        let Some(region) = region.and_then(|r| r.intersect(&self.region)) else {
            return Ok(());
        };
        if !self.draw {
            return Ok(());
        }
        let mask = if masked {
            self.clip.top_mask().map(Mask::data)
        } else {
            None
        };
        let filtered = images.pictures.get(resource_id, img, src, &p);
        let (ox, oy) = p.origin();
        let tint = (tint != u32::MAX).then(|| Tint::new(tint));
        let data = self.pixmap.data_mut();
        let n = (region.x1 - region.x0) as usize;
        for py in region.y0..region.y1 {
            let from = (py - oy) as usize * filtered.w as usize + (region.x0 - ox) as usize;
            let at = py as usize * cw as usize + region.x0 as usize;
            let row = filtered.data[from * 4..][..n * 4].chunks_exact(4);
            let under = data[at * 4..][..n * 4].chunks_exact_mut(4);
            for (i, (q, d)) in row.zip(under).enumerate() {
                let q = match &tint {
                    Some(t) => t.over(q),
                    None => [q[0], q[1], q[2], q[3]],
                };
                over_highp(d, q, mask.map_or(255, |m| m[at + i]));
            }
        }
        Ok(())
    }

    /// Lay `src` over the pixels `all` of the canvas, composited as
    /// `draw_pixmap` composites a sampled pixmap: pixel column `px` takes
    /// column `column(px)` of `src` and pixel row `py` its row `row(py)`,
    /// both counted within it. Each pixel is sampled on its own, so
    /// cutting the region to a plain clip, or to the pass's region,
    /// changes nothing in it.
    fn composite(
        &mut self,
        src: &Source<'_>,
        all: Pixels,
        column: impl Fn(i32) -> usize,
        row: impl Fn(i32) -> usize,
    ) -> Result<(), Exhausted> {
        let cw = self.pixmap.width();
        let (region, masked) = match self.through(None, true)? {
            Through::Canvas => (Some(all), false),
            Through::Pixels(b) => (all.intersect(&b), false),
            Through::Mask => (Some(all), true),
        };
        let Some(region) = region.and_then(|r| r.intersect(&self.region)) else {
            return Ok(());
        };
        if !self.draw {
            return Ok(());
        }
        let mask = if masked {
            self.clip.top_mask().map(Mask::data)
        } else {
            None
        };
        let data = self.pixmap.data_mut();
        // The source column of a pixel depends on its x alone: computed
        // once per column, with the same expression as per pixel.
        let columns = &mut self.columns;
        columns.clear();
        columns.extend((region.x0..region.x1).map(|px| src.column(column(px))));
        for py in region.y0..region.y1 {
            let src_row = src.row(row(py));
            let at = py as usize * cw as usize;
            for (px, &sx) in (region.x0..region.x1).zip(columns.iter()) {
                let q = &src_row[sx * 4..sx * 4 + 4];
                let a = u32::from(q[3]);
                let src = [
                    ((u32::from(q[0]) * a + 127) / 255) as u8,
                    ((u32::from(q[1]) * a + 127) / 255) as u8,
                    ((u32::from(q[2]) * a + 127) / 255) as u8,
                    q[3],
                ];
                let i = at + px as usize;
                let m = mask.map_or(255, |m| m[i]);
                over_highp(&mut data[i * 4..i * 4 + 4], src, m);
            }
        }
        Ok(())
    }

    fn clip_push(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32) {
        if !sane(&[x, y, w, h, radius]) {
            self.clip.push(ClipShape {
                rect: None,
                radius: 0.0,
            });
            return;
        }
        let s = self.scale;
        self.clip.push(ClipShape {
            rect: Rect::from_xywh(x * s, y * s, (w * s).max(0.0), (h * s).max(0.0)),
            radius: (radius * s).max(0.0),
        });
    }

    /// Where a text op's glyphs may go: the canvas, or the plain clip's
    /// pixels, and whether through the mask.
    fn text_limit(&mut self) -> Result<(Pixels, bool), Exhausted> {
        let (cw, ch) = (self.pixmap.width(), self.pixmap.height());
        let canvas = Pixels {
            x0: 0,
            y0: 0,
            x1: cw as i32,
            y1: ch as i32,
        };
        Ok(match self.through(None, true)? {
            Through::Canvas => (canvas, false),
            Through::Pixels(b) => (b, false),
            Through::Mask => (canvas, true),
        })
    }

    fn text(
        &mut self,
        x: f32,
        y: f32,
        max_w: f32,
        style_id: u16,
        text: &[u8],
    ) -> Result<(), Exhausted> {
        if let TextSource::Resolved(ops, images) = self.text {
            return self.text_resolved(ops, images, text.len());
        }
        let TextSource::Engine(engine) = &mut self.text else {
            unreachable!("handled above")
        };
        // Invalid UTF-8 is drawn lossily; the module is told nothing extra (SPEC-6.4.1).
        let s = String::from_utf8_lossy(text);
        let Some(style) = engine.get_style(style_id) else {
            return Ok(());
        };
        if self.clip.bounds().is_none() {
            return Ok(());
        }
        // Shaping is paid up front per byte; the glyphs as they are blitted.
        self.budget
            .charge((text.len() as u64).saturating_mul(PIPELINE_WEIGHT))?;
        let rgba = style.color;
        let scale = self.scale;
        let (limit, masked) = self.text_limit()?;
        let limit = limit.intersect(&self.region);
        let mask = if masked { self.clip.top_mask() } else { None };
        let pixmap = &mut self.pixmap;
        let tint = tint_table(rgba);
        let draw = self.draw;
        let mut glyph_px = 0u64;
        let TextSource::Engine(engine) = &mut self.text else {
            unreachable!("handled above")
        };
        let _ = engine.rasterize(style_id, (x, y), max_w, scale, &s, |g| {
            glyph_px += u64::from(g.image.placement.width) * u64::from(g.image.placement.height);
            if let (true, Some(limit)) = (draw, &limit) {
                blit_glyph(pixmap, limit, mask, g.x, g.y, g.image, &tint, rgba & 0xFF);
            }
        });
        self.budget
            .charge_done(glyph_px.saturating_mul(PIPELINE_WEIGHT));
        Ok(())
    }

    /// A `LETTER`, `COMPOSE` or `FIND` (SPEC appendix K): charged as a
    /// `RECT` with the same box and colour, whatever the text is
    /// (SPEC-K.3.4), then the glyphs the window's process drew for it,
    /// clipped to the box and the clip, over the marks under them. Nothing
    /// is laid out here.
    fn sealed(
        &mut self,
        [x, y, w, h]: [f32; 4],
        rgba: u32,
        drawn: Option<&crate::sealed::Drawn>,
    ) -> Result<(), Exhausted> {
        let draw = std::mem::replace(&mut self.draw, false);
        let charged = self.rect(x, y, w, h, 0.0, rgba);
        self.draw = draw;
        charged?;
        let (Some(visible), Some(drawn), true) = (self.footprint, drawn, self.draw) else {
            return Ok(());
        };
        let (limit, masked) = self.text_limit()?;
        let Some(target) = visible
            .intersect(&limit)
            .and_then(|t| t.intersect(&self.region))
        else {
            return Ok(());
        };
        let s = self.scale;
        let (ox, oy) = ((x * s).round() as i32, (y * s).round() as i32);
        let mask = if masked { self.clip.top_mask() } else { None };
        let cw = self.pixmap.width() as usize;
        for ([l, t, r, b], color) in &drawn.marks {
            let mark = Pixels {
                x0: ox.saturating_add(*l),
                y0: oy.saturating_add(*t),
                x1: ox.saturating_add(*r),
                y1: oy.saturating_add(*b),
            };
            let Some(p) = mark.intersect(&target) else {
                continue;
            };
            let px = tint_table(*color)[255];
            let m = mask.map(Mask::data);
            let data = self.pixmap.data_mut();
            for yy in p.y0..p.y1 {
                for xx in p.x0..p.x1 {
                    let at = yy as usize * cw + xx as usize;
                    over_highp(&mut data[at * 4..at * 4 + 4], px, m.map_or(255, |m| m[at]));
                }
            }
        }
        let tint = tint_table(rgba);
        for (gx, gy, image) in drawn.glyphs.iter() {
            let (gx, gy) = (ox.saturating_add(*gx), oy.saturating_add(*gy));
            blit_glyph(
                &mut self.pixmap,
                &target,
                mask,
                gx,
                gy,
                image,
                &tint,
                rgba & 0xFF,
            );
        }
        Ok(())
    }

    /// [`Canvas::text`] from a run resolved before the pass: the same
    /// checks, charges and pixels.
    fn text_resolved(
        &mut self,
        ops: &[Option<TextOp>],
        images: &[SwashImage],
        bytes: usize,
    ) -> Result<(), Exhausted> {
        let Some(Some(op)) = ops.get(self.op) else {
            return Ok(());
        };
        if self.clip.bounds().is_none() {
            return Ok(());
        }
        self.budget
            .charge((bytes as u64).saturating_mul(PIPELINE_WEIGHT))?;
        let (limit, masked) = self.text_limit()?;
        let run = &op.run;
        self.footprint = run.bounds.and_then(|b| b.intersect(&limit));
        let target = self.footprint.and_then(|f| f.intersect(&self.region));
        if let (true, Some(target)) = (self.draw, target) {
            let rgba = op.color;
            let tint = tint_table(rgba);
            let mask = if masked { self.clip.top_mask() } else { None };
            for g in &run.glyphs {
                let image = &images[g.image as usize];
                blit_glyph(
                    &mut self.pixmap,
                    &target,
                    mask,
                    g.x,
                    g.y,
                    image,
                    &tint,
                    rgba & 0xFF,
                );
            }
        }
        self.budget
            .charge_done(run.px.saturating_mul(PIPELINE_WEIGHT));
        Ok(())
    }
}

/// The premultiplied pixel M3 built for each glyph coverage `0..=255` in a
/// style colour `rgba`: `alpha = (cov × a + 127) / 255`, each channel
/// `(c × alpha + 127) / 255`. One table per text run, so the pixels of a
/// glyph are table lookups.
fn tint_table(rgba: u32) -> [[u8; 4]; 256] {
    let (r, g, b, a) = (
        (rgba >> 24) & 0xFF,
        (rgba >> 16) & 0xFF,
        (rgba >> 8) & 0xFF,
        rgba & 0xFF,
    );
    std::array::from_fn(|cov| {
        let alpha = (cov as u32 * a + 127) / 255;
        [
            ((r * alpha + 127) / 255) as u8,
            ((g * alpha + 127) / 255) as u8,
            ((b * alpha + 127) / 255) as u8,
            alpha as u8,
        ]
    })
}

/// Composite one glyph bitmap onto the pixmap within `limit`, through the
/// clip mask when there is one, as `draw_pixmap` composites the
/// premultiplied glyph pixmap M3 built for it ([`over_highp`]): coverage
/// tinted with `tint` ([`tint_table`]), subpixel coverage averaged first,
/// colour bitmaps keeping their colour with the style alpha `alpha`
/// applied. A bitmap shorter than its placement says draws nothing.
#[allow(clippy::too_many_arguments)]
fn blit_glyph(
    pixmap: &mut Pixmap,
    limit: &Pixels,
    mask: Option<&Mask>,
    gx: i32,
    gy: i32,
    image: &SwashImage,
    tint: &[[u8; 4]; 256],
    alpha: u32,
) {
    let (w, h) = (image.placement.width, image.placement.height);
    let n = (w as usize) * (h as usize);
    let bytes_per_px = match image.content {
        SwashContent::Mask => 1,
        SwashContent::SubpixelMask => 3,
        SwashContent::Color => 4,
    };
    if n == 0 || image.data.len() < n * bytes_per_px {
        return;
    }
    let glyph = Pixels {
        x0: gx,
        y0: gy,
        x1: gx.saturating_add(w as i32),
        y1: gy.saturating_add(h as i32),
    };
    let Some(region) = glyph.intersect(limit) else {
        return;
    };
    let cw = pixmap.width() as usize;
    let mask = mask.map(Mask::data);
    let data = pixmap.data_mut();
    let src = &image.data;
    let (x0, x1) = (region.x0 as usize, region.x1 as usize);
    let gx0 = (region.x0 - gx) as usize;
    for y in region.y0..region.y1 {
        let at = y as usize * cw;
        let dst = &mut data[(at + x0) * 4..(at + x1) * 4];
        let masks = mask.map(|m| &m[at + x0..at + x1]);
        let k0 = (y - gy) as usize * w as usize + gx0;
        let len = x1 - x0;
        let m_at = |j: usize| masks.map_or(255, |m| m[j]);
        match image.content {
            SwashContent::Mask => {
                for (j, (&cov, d)) in src[k0..k0 + len]
                    .iter()
                    .zip(dst.chunks_exact_mut(4))
                    .enumerate()
                {
                    over_highp(d, tint[usize::from(cov)], m_at(j));
                }
            }
            SwashContent::SubpixelMask => {
                for (j, (c, d)) in src[k0 * 3..(k0 + len) * 3]
                    .chunks_exact(3)
                    .zip(dst.chunks_exact_mut(4))
                    .enumerate()
                {
                    let cov = (u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2])) / 3;
                    over_highp(d, tint[cov as usize], m_at(j));
                }
            }
            SwashContent::Color => {
                for (j, (p, d)) in src[k0 * 4..(k0 + len) * 4]
                    .chunks_exact(4)
                    .zip(dst.chunks_exact_mut(4))
                    .enumerate()
                {
                    let a = (u32::from(p[3]) * alpha + 127) / 255;
                    let px = [
                        ((u32::from(p[0]) * a + 127) / 255) as u8,
                        ((u32::from(p[1]) * a + 127) / 255) as u8,
                        ((u32::from(p[2]) * a + 127) / 255) as u8,
                        a as u8,
                    ];
                    over_highp(d, px, m_at(j));
                }
            }
        }
    }
}

impl<'a> Canvas<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        pixmap: Pixmap,
        scale: f32,
        budget: u64,
        text: TextSource<'a>,
        images: &'a ImageCache,
        draw: bool,
        region: Pixels,
    ) -> Self {
        let (w, h) = (pixmap.width(), pixmap.height());
        Self {
            pixmap,
            scale,
            clip: Clip::new(w, h, !draw),
            budget: Budget {
                limit: budget,
                used: 0,
            },
            text,
            images,
            builder: PathBuilder::new(),
            row: Vec::new(),
            columns: Vec::new(),
            draw,
            region,
            op: 0,
            footprint: None,
        }
    }

    /// Process `ops[..stop]` in order (SPEC-6.1.3) until the list ends or
    /// the budget runs out: `(ops done, truncated)`. With `skip`, a
    /// drawing op whose footprint misses the region is passed over (clip
    /// pushes and pops never are); with `record`, every op's footprint is
    /// pushed there.
    fn run(
        &mut self,
        ops: &[Op],
        stop: usize,
        skip: Option<&[Option<Pixels>]>,
        mut record: Option<&mut Vec<Option<Pixels>>>,
    ) -> (usize, bool) {
        // Ops with non-finite or absurd values are skipped (`MAX_MAGNITUDE`);
        // `CLIP_PUSH` is the exception and always pushes, see `Canvas::clip_push`.
        // A rounded clip (`radius > 0`) clips to a rounded rectangle (SPEC-5.2.3).
        let mut ops_done = 0;
        let mut truncated = false;
        for (i, op) in ops.iter().enumerate().take(stop) {
            // The 3D layer was charged and drawn before the canvas
            // (SPEC-D.4.1); its ops draw nothing here, cost nothing more and
            // have no footprint.
            if matches!(
                op,
                Op::Scene(_)
                    | Op::Mesh(_)
                    | Op::Look(_)
                    | Op::Light(_)
                    | Op::Glass(_)
                    | Op::Shade(_)
                    | Op::Grade(_)
                    | Op::Relief(_)
                    | Op::Bend(_)
                    | Op::Sparks(_)
                    | Op::Trail(_)
                    | Op::Toon(_)
                    | Op::Focus(_)
                    | Op::Rim(_)
                    | Op::Air(_)
                    | Op::Water(_)
                    | Op::Many(_)
                    | Op::Matter(_)
                    | Op::Cut(_)
                    | Op::Mirror(_)
                    | Op::Far(_)
                    | Op::Sheer(_)
                    | Op::Wind(_)
                    | Op::Clouds(_)
            ) {
                if let Some(r) = record.as_deref_mut() {
                    r.push(None);
                }
                ops_done += 1;
                continue;
            }
            if self.budget.exhausted() || self.budget.charge(OP_UNITS).is_err() {
                truncated = true;
                break;
            }
            if let Some(skip) = skip {
                let drawing = !matches!(op, Op::ClipPush { .. } | Op::ClipPop);
                let reaches = skip
                    .get(i)
                    .copied()
                    .flatten()
                    .is_some_and(|f| f.intersect(&self.region).is_some());
                if drawing && !reaches {
                    ops_done += 1;
                    continue;
                }
            }
            self.op = i;
            self.footprint = None;
            let drawn = match op {
                Op::Rect {
                    x,
                    y,
                    w,
                    h,
                    radius,
                    color,
                } if sane(&[*x, *y, *w, *h, *radius]) => self.rect(*x, *y, *w, *h, *radius, *color),
                Op::Text {
                    x,
                    y,
                    max_w,
                    style_id,
                    text,
                } if sane(&[*x, *y]) => self.text(*x, *y, *max_w, *style_id, text),
                Op::Image {
                    x,
                    y,
                    w,
                    h,
                    resource_id,
                    fit,
                } if sane(&[*x, *y, *w, *h]) => self.image(*x, *y, *w, *h, *resource_id, *fit),
                Op::Sprite {
                    x,
                    y,
                    w,
                    h,
                    resource_id,
                    src,
                    flags,
                } if sane(&[*x, *y, *w, *h]) => {
                    self.sprite(*x, *y, *w, *h, *resource_id, *src, *flags)
                }
                Op::Picture {
                    x,
                    y,
                    w,
                    h,
                    resource_id,
                    src,
                    tint,
                } if sane(&[*x, *y, *w, *h]) => {
                    self.picture(*x, *y, *w, *h, *resource_id, *src, *tint)
                }
                Op::Path {
                    color,
                    stroke_w,
                    cmds,
                } if sane_path(cmds, *stroke_w) => self.path(cmds, *color, *stroke_w),
                Op::ClipPush { x, y, w, h, radius } => {
                    self.clip_push(*x, *y, *w, *h, *radius);
                    Ok(())
                }
                Op::ClipPop => {
                    self.clip.pop();
                    Ok(())
                }
                Op::Letter(l) if sane(&[l.x, l.y, l.w, l.h]) => {
                    let drawn = self.images.sealed.letter(l, self.scale);
                    self.sealed([l.x, l.y, l.w, l.h], l.color, drawn)
                }
                Op::Compose(c) if sane(&[c.x, c.y, c.w, c.h]) => {
                    let drawn = self.images.sealed.compose(c, self.scale);
                    self.sealed([c.x, c.y, c.w, c.h], c.color, drawn)
                }
                Op::Find(f) if sane(&[f.x, f.y, f.w, f.h]) => {
                    let drawn = self.images.sealed.find(f, self.scale);
                    self.sealed([f.x, f.y, f.w, f.h], f.color, drawn)
                }
                Op::Rect { .. }
                | Op::Text { .. }
                | Op::Image { .. }
                | Op::Path { .. }
                | Op::Sprite { .. }
                | Op::Picture { .. }
                | Op::Letter(_)
                | Op::Compose(_)
                | Op::Find(_) => Ok(()),
                // The 3D layer is drawn under the list, before it
                // (SPEC-D.4.1): no footprint, nothing in this pass.
                Op::Scene(_)
                | Op::Mesh(_)
                | Op::Look(_)
                | Op::Light(_)
                | Op::Glass(_)
                | Op::Shade(_)
                | Op::Grade(_)
                | Op::Relief(_)
                | Op::Bend(_)
                | Op::Sparks(_)
                | Op::Trail(_)
                | Op::Toon(_)
                | Op::Focus(_)
                | Op::Rim(_)
                | Op::Air(_)
                | Op::Water(_)
                | Op::Many(_)
                | Op::Matter(_)
                | Op::Cut(_)
                | Op::Mirror(_)
                | Op::Far(_)
                | Op::Sheer(_)
                | Op::Wind(_)
                | Op::Clouds(_) => Ok(()),
            };
            if drawn.is_err() {
                truncated = true;
                break;
            }
            if let Some(r) = record.as_deref_mut() {
                r.push(self.footprint);
            }
            ops_done += 1;
        }
        (ops_done, truncated)
    }
}

/// `Err(BadSize)` unless `width` × `height` at `scale` is a canvas
/// [`render`] draws.
pub(crate) fn check_size(width: u32, height: u32, scale: f32) -> Result<IntSize, RenderError> {
    let scale_ok = scale.is_finite() && scale > 0.0;
    let side = 1..=MAX_CANVAS_SIDE_PX;
    if !side.contains(&width) || !side.contains(&height) || !scale_ok {
        return Err(RenderError::BadSize);
    }
    IntSize::from_wh(width, height).ok_or(RenderError::BadSize)
}

/// The whole canvas as a region.
pub(crate) fn whole(width: u32, height: u32) -> Pixels {
    Pixels {
        x0: 0,
        y0: 0,
        x1: width as i32,
        y1: height as i32,
    }
}

/// Rasterize a display list into a `width` × `height` physical-pixel image.
///
/// `width` and `height` are physical pixels; `scale` is the logical-to-physical
/// ratio (SPEC-6.3.1). The canvas starts opaque white. `images` holds the
/// package's resources, decoded by the runtime when `dl_image` ran
/// (SPEC-6.5.1); an `IMAGE` op naming a resource that is not decoded draws
/// [`IMAGE_PLACEHOLDER_COLOR`]. The work is bounded by
/// [`raster_budget_units`] (SPEC-5.3.3): when it runs out the remaining ops
/// are not drawn and the report says so.
///
/// This is the reference: headless rendering and the conformance suite
/// use it, and [`crate::Renderer`]'s faster path is tested against it
/// byte for byte.
pub fn render(
    display_list: &[u8],
    width: u32,
    height: u32,
    scale: f32,
    text: &mut TextEngine,
    images: &ImageCache,
) -> Result<Rendered, RenderError> {
    render_limited(display_list, width, height, scale, text, images, None).map(|(r, _)| r)
}

/// What the 3D layer of `display_list` is charged before the rest of the list
/// (SPEC-D.4.1), for whoever draws it some other way: nothing from
/// [`Charge::cut`] on may be drawn. `None` without a layer. The units are what
/// it costs at the most, which is quicker found than what it costs.
pub fn layer_charge(
    display_list: &[u8],
    width: u32,
    height: u32,
    scale: f32,
    images: &ImageCache,
) -> Result<Option<Charge>, RenderError> {
    let ops = vy_dl::decode(display_list).map_err(RenderError::Decode)?;
    check_size(width, height, scale)?;
    let Some(layer) = crate::scene3d::layer(&ops, images) else {
        return Ok(None);
    };
    let budget = raster_budget_units(width, height);
    #[cfg(feature = "gpu")]
    let (charge, _) = crate::counted::Counted::default().charge(
        &layer,
        (0, &images.models),
        (width, height, scale),
        (budget, budget / 4),
    );
    #[cfg(not(feature = "gpu"))]
    let charge = crate::scene3d::charge(&layer, width, height, scale, budget);
    Ok(Some(charge))
}

/// Rasterize only the 2D part of `display_list`, over nothing: the pixels
/// are premultiplied, and transparent where no op of it draws. For whoever
/// draws the list's 3D layer some other way and lays the rest over it. The
/// layer is charged first, as [`render`] charges it: with `layer`, what
/// [`layer_charge`] said, or counted out here. The report is the whole list's.
pub fn render_over(
    display_list: &[u8],
    width: u32,
    height: u32,
    scale: f32,
    text: &mut TextEngine,
    images: &ImageCache,
    layer: Option<Charge>,
) -> Result<Rendered, RenderError> {
    let ops = vy_dl::decode(display_list).map_err(RenderError::Decode)?;
    let size = check_size(width, height, scale)?;
    let budget = raster_budget_units(width, height);
    let exact = || {
        crate::scene3d::layer(&ops, images)
            .map(|l| crate::scene3d::charge(&l, width, height, scale, budget))
    };
    let mut given = layer.is_some();
    let mut charged = layer.or_else(exact);
    loop {
        let start = vec![0; width as usize * height as usize * 4];
        let pixmap = Pixmap::from_vec(start, size).ok_or(RenderError::BadSize)?;
        let mut canvas = Canvas::new(
            pixmap,
            scale,
            budget,
            TextSource::Engine(&mut *text),
            images,
            true,
            whole(width, height),
        );
        canvas.budget.used = charged.map_or(0, |c| c.units);
        let (ops_done, truncated) = match charged.and_then(|c| c.cut) {
            Some(at) => (at, true),
            None => canvas.run(&ops, ops.len(), None, None),
        };
        // What was given is the most it costs: the rest may fit after what
        // it does cost.
        if truncated && std::mem::take(&mut given) {
            charged = exact();
            continue;
        }
        return Ok(Rendered {
            image: RgbaImage {
                width,
                height,
                data: canvas.pixmap.take(),
            },
            report: RasterReport {
                truncated,
                ops_done,
                units: canvas.budget.used,
                budget,
            },
        });
    }
}

/// What became of a list's 3D layer in a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayerFate {
    /// The list has no layer that can be drawn: none, or one that breaks
    /// SPEC-D.6.3, which nobody draws.
    #[default]
    None,
    /// Drawn, all of it or as much as fits in the budget (SPEC-D.4.1).
    Drawn,
    /// Left out, as a window without a GPU leaves out a heavy one
    /// (SPEC-11.3.4): the page needs a GPU.
    LeftOut,
    /// Left out because the GPU itself took too long over the page's layers
    /// ([`crate::layer_time`]).
    TooSlow,
}

/// [`render`], but a 3D layer charged more than `limit` units is left out
/// (SPEC-11.3.4): its area is the scene's clear colour, and the rest of the
/// list is drawn and reported as if it had been drawn. A window without a
/// GPU draws with the window's pixels as the limit; `None` draws every
/// layer, as headless rendering does.
pub fn render_limited(
    display_list: &[u8],
    width: u32,
    height: u32,
    scale: f32,
    text: &mut TextEngine,
    images: &ImageCache,
    limit: Option<u64>,
) -> Result<(Rendered, LayerFate), RenderError> {
    let ops = vy_dl::decode(display_list).map_err(RenderError::Decode)?;
    let size = check_size(width, height, scale)?;
    let budget = raster_budget_units(width, height);
    // Opaque white, premultiplied: every byte 255; or the 3D layer, which
    // is opaque too, under the list's other ops and charged before them
    // (SPEC-D.4.1): the meshes that fit are drawn, and when one does not
    // nothing after it in the list is.
    let mut fate = LayerFate::None;
    let (start, layer_units, cut) = match crate::scene3d::layer(&ops, images) {
        Some(layer) => {
            let charge = crate::scene3d::charge(&layer, width, height, scale, budget);
            let left_out = limit.is_some_and(|l| charge.units > l);
            fate = if left_out {
                LayerFate::LeftOut
            } else {
                LayerFate::Drawn
            };
            // Left out: the clear colour, and nothing of the layer is made,
            // not even the light and the curve of a `LOOK`.
            let start = if left_out {
                crate::scene3d::left_out(&layer, width, height)
            } else {
                crate::scene3d::draw(&layer, width, height, scale, charge.meshes)
            };
            (start, charge.units, charge.cut)
        }
        None => (vec![255; width as usize * height as usize * 4], 0, None),
    };
    let pixmap = Pixmap::from_vec(start, size).ok_or(RenderError::BadSize)?;
    let mut canvas = Canvas::new(
        pixmap,
        scale,
        budget,
        TextSource::Engine(text),
        images,
        true,
        whole(width, height),
    );
    canvas.budget.used = layer_units;
    let (ops_done, truncated) = match cut {
        Some(at) => (at, true),
        None => canvas.run(&ops, ops.len(), None, None),
    };
    // The canvas starts opaque and every op blends source over it, so every
    // pixel stays opaque and demultiplying would change nothing.
    let data = canvas.pixmap.take();
    debug_assert!(data.chunks_exact(4).all(|p| p[3] == 255));
    Ok((
        Rendered {
            image: RgbaImage {
                width,
                height,
                data,
            },
            report: RasterReport {
                truncated,
                ops_done,
                units: canvas.budget.used,
                budget,
            },
        },
        fate,
    ))
}

std::thread_local! {
    /// The canvas of the last [`dry_pass`], for the next of its size: in a
    /// browser every byte of a new one is written, for a large window in a
    /// quarter of a frame.
    static BLANK: std::cell::Cell<Option<Pixmap>> = const { std::cell::Cell::new(None) };
}

/// The accounting pass of [`crate::Renderer`]: everything [`render`]
/// charges, in the same order, and nothing drawn, after `start` units of a
/// 3D layer drawn under the list (0 without one). Returns the report the
/// reference would give and every finished op's footprint (`None` for an
/// op that can change no pixel); the list after a truncation has none.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dry_pass(
    ops: &[Op],
    width: u32,
    height: u32,
    scale: f32,
    text_ops: &[Option<TextOp>],
    glyph_images: &[SwashImage],
    images: &ImageCache,
    start: u64,
) -> Result<(RasterReport, Vec<Option<Pixels>>), RenderError> {
    let size = check_size(width, height, scale)?;
    // Never written: the pages of a zeroed allocation stay unmapped.
    let pixmap = (BLANK
        .take()
        .filter(|p| (p.width(), p.height()) == (width, height)))
    .or_else(|| Pixmap::new(size.width(), size.height()))
    .ok_or(RenderError::BadSize)?;
    let budget = raster_budget_units(width, height);
    let mut canvas = Canvas::new(
        pixmap,
        scale,
        budget,
        TextSource::Resolved(text_ops, glyph_images),
        images,
        false,
        whole(width, height),
    );
    // What the 3D layer was charged before the list's 2D part, as
    // [`render`] charges it (SPEC-D.4.1).
    canvas.budget.used = start;
    let mut footprints = Vec::with_capacity(ops.len());
    let (ops_done, truncated) = canvas.run(ops, ops.len(), None, Some(&mut footprints));
    let report = RasterReport {
        truncated,
        ops_done,
        units: canvas.budget.used,
        budget,
    };
    BLANK.set(Some(canvas.pixmap));
    Ok((report, footprints))
}

/// Draw `ops[..stop]` into `region` of `pixmap`, a canvas of the whole
/// frame's size, exactly as [`render`] draws those pixels: the region is
/// first set to the canvas's opaque white, ops whose footprint misses it
/// are passed over, and the budget is not charged (the dry pass decided
/// `stop`). Pixels outside the region are left in any state.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_region(
    ops: &[Op],
    stop: usize,
    footprints: &[Option<Pixels>],
    region: Pixels,
    mut pixmap: Pixmap,
    scale: f32,
    text_ops: &[Option<TextOp>],
    glyph_images: &[SwashImage],
    images: &ImageCache,
) -> Pixmap {
    let w = pixmap.width() as usize;
    {
        let data = pixmap.data_mut();
        let (x0, x1) = (region.x0 as usize * 4, region.x1 as usize * 4);
        for y in region.y0..region.y1 {
            let at = y as usize * w * 4;
            data[at + x0..at + x1].fill(255);
        }
    }
    let mut canvas = Canvas::new(
        pixmap,
        scale,
        u64::MAX,
        TextSource::Resolved(text_ops, glyph_images),
        images,
        true,
        region,
    );
    canvas.run(ops, stop, Some(footprints), None);
    canvas.pixmap
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use vy_dl::{DisplayList, Fit};

    /// `exact_pixels` must agree with tiny-skia's own non-anti-aliased fill
    /// of the same rectangle, which is what a clip mask used to be built
    /// from: the fast path for rectangles under rectangular clips is only
    /// correct if the two never differ, so a few hundred thousand random
    /// rectangles, with edges on and around pixel centres and outside the
    /// canvas, are compared mask against mask.
    #[test]
    fn exact_pixels_match_tiny_skia() {
        let _serial = crate::tests::serial();
        let (w, h) = (24u32, 17u32);
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let coord = |v: u64, lo: f32, hi: f32| lo + (v % 100_000) as f32 / 100_000.0 * (hi - lo);
        let mut checked = 0;
        for i in 0..200_000u32 {
            let (a, b, c, d) = (next(), next(), next(), next());
            // Mostly inside, sometimes off the canvas; sizes from slivers up.
            let x = coord(a, -3.0, w as f32 + 3.0);
            let y = coord(b, -3.0, h as f32 + 3.0);
            let (rw, rh) = match i % 7 {
                0 => (coord(c, 0.0, 0.001), coord(d, 0.0, 5.0)),
                1 => (coord(c, 0.0, 5.0), coord(d, 0.0, 0.001)),
                _ => (coord(c, 0.0, 12.0), coord(d, 0.0, 12.0)),
            };
            // Edges exactly on pixel centres and boundaries too.
            let snap = |v: f32| match i % 5 {
                0 => v.floor() + 0.5,
                1 => v.floor(),
                _ => v,
            };
            let (x, y) = (snap(x), snap(y));
            let Some(r) = Rect::from_xywh(x, y, rw, rh) else {
                continue;
            };
            let mut mask = Mask::new(w, h).unwrap();
            mask.fill_path(
                &PathBuilder::from_rect(r),
                FillRule::Winding,
                false,
                Transform::identity(),
            );
            let mut mine = Mask::new(w, h).unwrap();
            if let Some(p) = exact_pixels(&r, w, h) {
                fill_pixels(&mut mine, &p, w);
            }
            assert_eq!(
                mine.data(),
                mask.data(),
                "rect {x} {y} {rw} {rh}: exact_pixels {:?}",
                exact_pixels(&r, w, h)
            );
            checked += 1;
        }
        assert!(checked > 150_000);
    }

    /// The budget constants hold the frames the spec sentence is about: a
    /// legal 2 000-op frame at 1080p fits with margin, 65 000 full-screen
    /// rectangles at 1280 × 800 do not.
    #[test]
    fn budget_sizing() {
        let legal = 2_000 * (OP_UNITS + 100 * 50) + 2_000 * 200 * PIPELINE_WEIGHT;
        assert!(legal * 4 < raster_budget_units(1920, 1080), "{legal}");
        let hostile = 65_000 * (OP_UNITS + 1280 * 800);
        assert!(hostile > raster_budget_units(1280, 800) * 100);
        assert_eq!(raster_budget_units(1280, 800), RASTER_BUDGET_UNITS);
        assert_eq!(raster_budget_units(1, 1), RASTER_BUDGET_UNITS);
        assert_eq!(
            raster_budget_units(3840, 2160),
            3840 * 2160 * RASTER_BUDGET_OVERDRAWS
        );
        assert_eq!(multiply_coverage(255, 255), 255);
        assert_eq!(multiply_coverage(100, 255), 100);
        assert_eq!(multiply_coverage(0, 77), 0);
        assert_eq!(multiply_coverage(128, 128), 64);
    }

    /// The largest `f32` below one is not opaque to tiny-skia but stores
    /// the same colour bytes as alpha one, for every channel value: the
    /// arithmetic of `Color::premultiply` and `push_uniform_color`.
    #[test]
    fn alpha_below_one_stores_the_same_colour() {
        assert_eq!(ALPHA_BELOW_ONE.next_up(), 1.0);
        let q = |v: f32| (v * 255.0 + 0.5) as u16;
        for v in 0..=255u8 {
            let opaque = Color::from_rgba8(v, v, v, 255).premultiply();
            let mut c = Color::from_rgba8(v, v, v, 255);
            c.set_alpha(ALPHA_BELOW_ONE);
            assert!(!c.is_opaque());
            let below = c.premultiply();
            assert_eq!(q(below.red()), q(opaque.red()), "{v}");
            assert_eq!(q(below.alpha()), 255);
        }
        for rgba in [0x2F5B_D6FFu32, 0xFFFF_FFFF, 0x0000_00FF, 0x6688_AAFF] {
            assert_eq!(uniform_u16(rgba), {
                let c = paint_over(rgba);
                let tiny_skia::Shader::SolidColor(c) = c.shader else {
                    unreachable!()
                };
                let p = c.premultiply();
                [q(p.red()), q(p.green()), q(p.blue()), q(p.alpha())]
            });
        }
    }

    /// `round_even_u8` is `round_ties_even` on 0..=255: every value with a
    /// fraction of a half, near a half and arbitrary.
    #[test]
    fn round_even_u8_is_round_ties_even() {
        let mut v = 0.0f32;
        while v <= 255.0 {
            for x in [
                v,
                v.next_up(),
                v.next_down().max(0.0),
                v + 0.5,
                (v + 0.5).next_up(),
            ] {
                if x <= 255.0 {
                    assert_eq!(round_even_u8(x), x.round_ties_even() as u8, "{x}");
                }
            }
            v += 0.125;
        }
        let mut g = Gen(7);
        for _ in 0..1_000_000 {
            let x = (g.next() >> 40) as f32 / (1u64 << 24) as f32 * 255.0;
            assert_eq!(round_even_u8(x), x.round_ties_even() as u8, "{x}");
        }
    }

    /// `over_highp` is the arithmetic of `draw_pixmap`, checked over every
    /// source alpha, every premultiplied source channel at or under it and
    /// every destination channel, on an opaque destination and on one whose
    /// alpha varies; and through a clip mask for a spread of coverages. A
    /// debug build checks every seventh destination value (and 254, 255),
    /// so the suite stays quick; a release build (the CI bench job) checks
    /// them all.
    #[test]
    fn over_highp_is_what_draw_pixmap_does() {
        let _serial = crate::tests::serial();
        use tiny_skia::PixmapPaint;
        let dsts: Vec<u32> = if cfg!(debug_assertions) {
            (0..256).step_by(7).chain([254, 255]).collect()
        } else {
            (0..256).collect()
        };
        let check = |sa: u32, dst_px: &dyn Fn(u32) -> [u8; 4], m: Option<u8>| {
            let (w, h) = (dsts.len() as u32, sa + 1);
            let mut src = Pixmap::new(w, h).unwrap();
            let mut dst = Pixmap::new(w, h).unwrap();
            for sc in 0..=sa {
                for (x, &d) in dsts.iter().enumerate() {
                    let i = ((sc * w + x as u32) * 4) as usize;
                    src.data_mut()[i..i + 4].copy_from_slice(&[
                        sc as u8,
                        (sa - sc) as u8,
                        sc as u8 / 2,
                        sa as u8,
                    ]);
                    dst.data_mut()[i..i + 4].copy_from_slice(&dst_px(d));
                }
            }
            let mut mine = dst.clone();
            let mask = m.map(|m| {
                let mut mask = Mask::new(w, h).unwrap();
                mask.data_mut().fill(m);
                mask
            });
            dst.draw_pixmap(
                0,
                0,
                src.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                mask.as_ref(),
            );
            let s = src.data();
            for (i, d) in mine.data_mut().chunks_exact_mut(4).enumerate() {
                let p = [s[i * 4], s[i * 4 + 1], s[i * 4 + 2], s[i * 4 + 3]];
                over_highp(d, p, m.unwrap_or(255));
            }
            assert_eq!(mine.data(), dst.data(), "sa {sa}, mask {m:?}");
        };
        let opaque = |d: u32| [d as u8, (255 - d) as u8, (d / 3) as u8, 255];
        let varying = |d: u32| [d as u8, (d / 2) as u8, 0, d as u8];
        for sa in 0..=255 {
            check(sa, &opaque, None);
            check(sa, &varying, None);
        }
        for m in [0u8, 1, 2, 17, 64, 127, 128, 200, 254, 255] {
            for sa in (0..=255).step_by(15).chain([254, 255]) {
                check(sa, &opaque, Some(m));
            }
        }
    }

    /// A deterministic generator for the differential tests.
    pub(crate) struct Gen(pub(crate) u64);

    impl Gen {
        pub(crate) fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        pub(crate) fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
        /// A coordinate: whole, half, quarter or any value, sometimes off the canvas.
        pub(crate) fn coord(&mut self, max: f32) -> f32 {
            let whole = self.below((max as u64) + 20) as f32 - 10.0;
            match self.below(5) {
                0 | 1 => whole,
                2 => whole + 0.5,
                3 => whole + 0.25,
                _ => whole + (self.below(1000) as f32) / 1000.0,
            }
        }
        pub(crate) fn length(&mut self, max: f32) -> f32 {
            match self.below(4) {
                0 => (1 + self.below(max as u64)) as f32,
                1 => (1 + self.below(12)) as f32 + 0.5,
                _ => (self.below((max * 1000.0) as u64) as f32) / 1000.0 + 0.01,
            }
        }
        pub(crate) fn color(&mut self) -> u32 {
            let rgb = (self.next() as u32) & 0xFFFF_FF00;
            match self.below(10) {
                0..=4 => rgb | 0xFF,
                5 => rgb,
                _ => rgb | (1 + self.below(254)) as u32,
            }
        }
    }

    /// SPEC-5.2.3: `stretch` fills the destination, and `cover` and
    /// `contain` fill it along the axis their scale comes from. A pixel is
    /// drawn when its centre lies in the destination, so the first column
    /// is the one whose centre is at or past the left edge, whatever the
    /// image's width (granskning 0029:9: `iw * (dw / iw)` in `f32` can come
    /// out short of `dw`, and with the edge on a pixel centre that column
    /// was lost). Swept over widths, heights and edges on and off pixel
    /// centres; and the witness the review found, 207 columns onto 53
    /// pixels from 0.5, is one where the old reckoning lost it.
    #[test]
    fn spec_5_2_3_an_image_fills_its_destination() {
        // The first pixel whose centre is at or past `e`, as `place` cuts.
        let first = |e: f32| (e - 0.5).ceil() as i32;
        let old_first = |n: u32, d: f32, len: f32| {
            let r = n as f32 * (len / n as f32);
            first(d.max(d + (len - r) / 2.0))
        };
        assert_eq!(old_first(207, 0.5, 53.0), 1, "the witness lost column 0");
        let p = place(fit::STRETCH as u8, 207, 9, 0.5, 0.0, 53.0, 9.0, 400, 400).unwrap();
        assert_eq!((p.px0, p.px1), (0, 53));
        let mut lost = 0;
        for n in 1..=300u32 {
            for len in [1.0f32, 7.0, 53.0, 99.5, 160.25, 211.0, 337.75] {
                for d in [0.5f32, 3.0, 10.5, 17.25, 100.5] {
                    lost += usize::from(old_first(n, d, len) != first(d));
                    // Stretched, along both axes.
                    let p = place(fit::STRETCH as u8, n, n, d, d, len, len, 1024, 1024).unwrap();
                    let want = (first(d), first(d + len).min(1024));
                    assert_eq!((p.px0, p.px1), want, "{n} onto {len} from {d}");
                    assert_eq!((p.py0, p.py1), want, "{n} onto {len} from {d}");
                    // Contained in a box taller than the image's shape:
                    // the width is the scale's, the height centred.
                    let p = place(fit::CONTAIN as u8, n, n, d, 0.0, len, 4.0 * len, 1024, 1024)
                        .unwrap();
                    assert_eq!((p.px0, p.px1), want, "contain {n} onto {len} from {d}");
                    // Covering a box wider than the image's shape: the
                    // width is the scale's, the height cut by the box.
                    let p = place(
                        fit::COVER as u8,
                        n,
                        n,
                        d,
                        0.0,
                        len,
                        (len / 4.0).max(1.0),
                        1024,
                        1024,
                    )
                    .unwrap();
                    assert_eq!((p.px0, p.px1), want, "cover {n} onto {len} from {d}");
                    // Where no column is narrower than a pixel, the first
                    // pixel takes the first column and the last the last:
                    // the scale is the destination's.
                    let column = |px: i32| ((px as f32 + 0.5 - p.rx) / p.kx).floor() as i64;
                    if len >= n as f32 {
                        assert_eq!(column(p.px0).clamp(0, i64::from(n) - 1), 0);
                        assert_eq!(
                            column(p.px1 - 1).clamp(0, i64::from(n) - 1),
                            i64::from(n) - 1,
                            "cover {n} onto {len} from {d}"
                        );
                    }
                }
            }
        }
        assert!(
            lost > 0,
            "the sweep holds cases the old reckoning got wrong"
        );

        // An image in a box of its own shape, the box's height worked out
        // by the page in `f32`: the two ratios differ in the last place,
        // and the scale `contain` and `cover` take is either. Both axes
        // span the box (granskning 0031:1: a 300 × 200 image in 100 by
        // 100 · 200 / 300 from 0.5 lost its first column).
        let p = place(
            fit::CONTAIN as u8,
            300,
            200,
            0.5,
            0.5,
            100.0,
            100.0 * 200.0 / 300.0,
            400,
            400,
        )
        .unwrap();
        assert_eq!((p.px0, p.px1), (0, 100));
        for (n, m) in [
            (300u32, 200u32),
            (207, 9),
            (16, 9),
            (640, 480),
            (1920, 1080),
            (3, 7),
            (1000, 999),
        ] {
            for len in [
                1.0f32, 7.0, 53.0, 99.5, 100.0, 160.25, 211.0, 337.75, 1234.5,
            ] {
                for d in [0.5f32, 3.0, 10.5, 17.25, 100.5] {
                    let tall = len * m as f32 / n as f32;
                    for mode in [fit::CONTAIN, fit::COVER, fit::STRETCH] {
                        let Some(p) = place(mode as u8, n, m, d, d, len, tall, 4096, 4096) else {
                            continue;
                        };
                        assert_eq!(
                            (p.px0, p.px1, p.py0, p.py1),
                            (first(d), first(d + len), first(d), first(d + tall)),
                            "fit {mode}: {n} x {m} in {len} x {tall} from {d}"
                        );
                    }
                }
            }
        }
        // A margin that is meant is kept: an image a little narrower than
        // its box is centred in it.
        let p = place(
            fit::CONTAIN as u8,
            98,
            100,
            0.0,
            0.0,
            100.0,
            100.0,
            400,
            400,
        )
        .unwrap();
        assert_eq!((p.px0, p.px1, p.py0, p.py1), (1, 99, 0, 100));
        // Even when it is a hundredth of a pixel: that bounds what counts
        // as rounding from above (granskning 0031, uppföljning 1).
        let p = place(
            fit::CONTAIN as u8,
            9_999,
            10_000,
            0.5,
            0.0,
            100.0,
            100.0,
            400,
            400,
        )
        .unwrap();
        assert!((p.rx - 0.505).abs() < 1.0e-4, "{}", p.rx);
        assert_eq!((p.px0, p.px1), (1, 100), "a margin of 0.01 px is kept");
    }

    /// SPEC-5.2.3, SPEC-2.1.5: the M3 rasterizer draws a stretched image
    /// whose left edge is on a pixel centre as this one does, first column
    /// and all; the random lists reach such an edge too seldom to hold
    /// either renderer to it (granskning 0031:7).
    #[test]
    fn spec_5_2_3_an_image_on_a_pixel_centre_draws_the_same_in_m3() {
        // 207 × 3, no two columns alike in their first channels; and
        // 300 × 200.
        let mut picture = RgbaImage::new(207, 3);
        for (i, p) in picture.data.chunks_exact_mut(4).enumerate() {
            p.copy_from_slice(&[
                (i % 207) as u8,
                (i % 207 / 2) as u8,
                (i / 207 * 90) as u8,
                255,
            ]);
        }
        let mut wide = RgbaImage::new(300, 200);
        for (i, p) in wide.data.chunks_exact_mut(4).enumerate() {
            p.copy_from_slice(&[(i % 300) as u8, (i / 300) as u8, (i % 7 * 30) as u8, 255]);
        }
        let mut images = ImageCache::empty(2);
        assert!(images.set_decoded(1, picture.clone()));
        assert!(images.set_decoded(2, wide.clone()));
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        // The review's witness, 300 × 200 contained in 100 by
        // 100 · 200 / 300 from 0.5 on both axes, near the corner where a
        // shift of a millionth of a pixel survives `f32` (granskning 0031,
        // uppföljning 7); 53 px from 0.5, and boxes whose edges land on
        // pixel centres at 1.25 and 1.5; and 207 × 3 contained in a box of
        // its own shape.
        dl.image(0.5, 0.5, 100.0, 100.0 * 200.0 / 300.0, 2, Fit::Contain)
            .unwrap();
        dl.image(0.5, 70.0, 53.0, 3.0, 1, Fit::Stretch).unwrap();
        dl.image(60.4, 70.0, 42.4, 3.0, 1, Fit::Stretch).unwrap();
        dl.image(0.5, 75.5, 100.0, 100.0 * 3.0 / 207.0, 1, Fit::Contain)
            .unwrap();
        dl.end().unwrap();
        for scale in [1.0, 1.25, 1.5] {
            same_as_m3(dl.bytes(), 220, 80, scale, &images);
        }
        let mut text = TextEngine::new();
        let img = render(dl.bytes(), 220, 80, 1.0, &mut text, &images)
            .unwrap()
            .image;
        // The first column of each, and of the witness its first row too.
        assert_eq!(img.pixel(0, 0).unwrap(), wide.pixel(0, 0).unwrap());
        assert_eq!(img.pixel(0, 70).unwrap(), picture.pixel(0, 0).unwrap());
        assert_eq!(img.pixel(0, 75).unwrap(), picture.pixel(0, 0).unwrap());
    }

    /// SPEC-D.3.2: a sprite's edges and pixels, and what the GL path makes
    /// of them. The edges are sixteenths to the nearest, halves up; the
    /// pixels are those whose centres lie within; the column and the row
    /// are below the source's size and never go back; and the walk a
    /// shader is given from any pixel (first, rest, step, span) gives the
    /// same column and row as the rule, with every number it adds up
    /// within 32 unsigned bits while the span is below 2^30.
    #[test]
    fn spec_d_3_2_sprite_placement_in_integers() {
        let at = |x: f32, w: f32, s: f32| SpritePlace::new(x, 0.0, w, 1.0, s, 64, 4);
        // 16 logical pixels at 1.5: 24 physical, from 3 to 27.
        let p = at(2.0, 16.0, 1.5).unwrap();
        assert_eq!((p.l, p.r, p.px0, p.px1), (48, 432, 3, 27));
        assert_eq!(
            (3..12).map(|px| p.column(px, 16)).collect::<Vec<_>>(),
            [0, 1, 1, 2, 3, 3, 4, 5, 5]
        );
        // A centre on the left edge is in, one on the right edge is out.
        let p = at(0.5, 2.0, 1.0).unwrap();
        assert_eq!((p.l, p.r, p.px0, p.px1), (8, 40, 0, 2));
        // Halves go up: 1/32 of a pixel is a sixteenth, just under it none.
        assert_eq!(at(0.03125, 4.0, 1.0).unwrap().l, 1);
        assert_eq!(at(0.031, 4.0, 1.0).unwrap().l, 0);
        assert_eq!(at(-0.03125, 4.0, 1.0).unwrap().l, 0);
        assert_eq!(at(-0.0313, 4.0, 1.0).unwrap().l, -1);
        // A half goes towards plus infinity, for a negative edge too
        // (SPEC-D.3.2: floor(16 v + 1/2), not away from zero): the edge at
        // -257.5 sixteenths is -257, and with it pixel column 1 takes
        // source column 44 of 64, not 45.
        let p = at(-12.875, 20.0, 1.25).unwrap();
        assert_eq!((p.l, p.r, p.px0, p.px1), (-257, 143, 0, 9));
        assert_eq!(p.column(1, 64), 44);
        // The right edge is (x + w) s, the sum rounded to `f32` and then
        // the product: the number a neighbour at `x + w` has for its left
        // edge. Not x s + w s, which differs here by a sixteenth, and in
        // the first of them by the pixel column 48. The numbers are
        // computed apart from this code (granskning 0030:3).
        for (x, w, s, l, r, columns) in [
            (35.156, 3.669, 1.25, 703, 776, (44, 48)),
            (172.275, 32.2, 1.25, 3446, 4089, (215, 256)),
            (155.415, 40.46, 1.75, 4352, 5485, (272, 343)),
        ] {
            let p = SpritePlace::new(x, 0.0, w, 1.0, s, 512, 4).unwrap();
            assert_eq!((p.l, p.r, (p.px0, p.px1)), (l, r, columns), "{x} {w} {s}");
            let next = SpritePlace::new(x + w, 0.0, w, 1.0, s, 512, 4).unwrap();
            assert_eq!(next.l, r, "the neighbour's left edge");
        }
        // An edge past 2^31 physical pixels is no edge (SPEC-D.3.4): at a
        // scale over 64 a coordinate within 2^24 reaches it.
        assert!(at(-16_777_216.0, 16_777_300.0, 128.0).is_some());
        assert!(at(-16_777_216.0, 16_777_300.0, 129.0).is_none());
        assert!(at(-9.0, 16_777_216.0, 128.0).is_some());
        assert!(at(-9.0, 16_777_216.0, 129.0).is_none());
        assert!(at(-3.0e9, 6.0e9, 1.0).is_none());
        // The two limits are the ones the listing of ABI 1.1 holds: the
        // renderer's limit for every op is the sprite's frozen one.
        assert_eq!(MAX_MAGNITUDE, vy_abi::sprite::MAX_MAGNITUDE);
        assert_eq!(vy_abi::sprite::MAX_EDGE, 2_147_483_648.0);
        // Nothing: no width, a width the other way, off the canvas, a
        // sliver between two centres, and what is no number.
        for (x, w) in [
            (5.0, 0.0),
            (5.0, -3.0),
            (64.0, 9.0),
            (-9.0, 9.0),
            (0.6, 0.3),
            (f32::NAN, 4.0),
            (0.0, f32::INFINITY),
            (f32::NEG_INFINITY, f32::INFINITY),
            (3.0e38, 3.0e38),
        ] {
            assert!(at(x, w, 1.0).is_none(), "{x} {w}");
        }
        assert!(SpritePlace::new(0.0, 5.0, 4.0, 0.0, 1.0, 64, 4).is_none());

        let mut g = Gen(0x5EED_3A1C);
        for case in 0..4000 {
            let s = [1.0, 1.25, 1.5, 1.75, 2.0, 0.75, 3.0, 1.1][g.below(8) as usize];
            let (cw, ch) = (1 + g.below(16_384) as u32, 1 + g.below(64) as u32);
            let far = [1.0, 1.0, 100.0, 100_000.0][g.below(4) as usize];
            let x = (g.coord(cw as f32) - 10.0) * far;
            let y = g.coord(ch as f32);
            let w = g.length(cw as f32 * 1.5) * far;
            let h = g.length(ch as f32 * 1.5);
            let (sw, sh) = (1 + g.below(8192) as u32, 1 + g.below(8192) as u32);
            let Some(p) = SpritePlace::new(x, y, w, h, s, cw, ch) else {
                continue;
            };
            assert!(
                0 <= p.px0 && p.px0 < p.px1 && p.px1 <= cw as i32,
                "case {case}"
            );
            assert!(
                0 <= p.py0 && p.py0 < p.py1 && p.py1 <= ch as i32,
                "case {case}"
            );
            let centre = |px: i32| 16 * i64::from(px) + 8;
            assert!(
                p.l <= centre(p.px0) && centre(p.px1 - 1) < p.r,
                "case {case}"
            );
            assert!(p.px0 == 0 || centre(p.px0 - 1) < p.l, "case {case}");
            assert!(p.px1 == cw as i32 || centre(p.px1) >= p.r, "case {case}");
            let from = p.px0 + g.below((p.px1 - p.px0) as u64) as i32;
            let walk = p.walk_x(from, sw);
            assert_eq!(walk.span, p.r - p.l);
            assert!(0 <= walk.rest && walk.rest < walk.span && walk.step == 16 * i64::from(sw));
            let mut last = 0;
            for px in from..p.px1 {
                let column = p.column(px, sw);
                assert!(column < sw as usize && column >= last, "case {case}");
                last = column;
                let sum = walk.rest + i64::from(px - from) * walk.step;
                if walk.span < 1 << 30 {
                    assert!(sum < 1 << 32, "case {case}: {sum}");
                }
                assert_eq!(
                    (walk.first + sum / walk.span) as usize,
                    column,
                    "case {case}: pixel {px} from {from}"
                );
            }
            let from = p.py0 + g.below((p.py1 - p.py0) as u64) as i32;
            let walk = p.walk_y(from, sh);
            for py in from..p.py1 {
                let sum = walk.rest + i64::from(py - from) * walk.step;
                assert_eq!((walk.first + sum / walk.span) as usize, p.row(py, sh));
                assert!(p.row(py, sh) < sh as usize);
            }
        }
    }

    /// SPEC-D.3.2: from the edges on, everything is counted exactly in
    /// integers, not in `f32`. Far out, where an `f32` no longer holds
    /// sixteenths, the edge is still the floor of the exact number: for a
    /// sprite from -687 879.125, 689 123.5625 wide at scale 1.5, the left
    /// edge is -16 509 099 sixteenths (in `f32` arithmetic it comes out
    /// as -16 509 098), and with it pixel column 352 takes column 8180 of
    /// a source 8192 wide, not 8179. The product behind that column does
    /// not fit in 32 bits (granskning före frysningen, sprites, bör 1;
    /// the numbers are worked out outside this code).
    #[test]
    fn spec_d_3_2_the_integers_are_exact_far_out() {
        // Both are sums an `f32` holds exactly: 23 and 24 bits.
        let (x, w) = (-(687_879.0f32 + 0.125), 689_123.0f32 + 0.5625);
        assert_eq!(
            (f64::from(x), f64::from(w)),
            (-687_879.125, 689_123.562_5),
            "the witness's numbers"
        );
        let p = SpritePlace::new(x, 0.0, w, 1.0, 1.5, 2048, 4).unwrap();
        assert_eq!((p.l, p.r), (-16_509_099, 29_867), "the edges, exactly");
        assert_eq!((p.px0, p.px1), (0, 1867));
        assert_eq!(p.column(352, 8192), 8180, "the column of pixel 352");
        let product = (16 * 352 + 8 - p.l) * 8192;
        assert_eq!(product, 135_288_741_888);
        assert!(product > i64::from(u32::MAX), "it would fit in 32 bits");
        // The walk a shader is given agrees.
        let walk = p.walk_x(352, 8192);
        assert_eq!(walk.first, 8180);
    }

    /// SPEC-D.3.2: the M3 rasterizer, which computes the rule on its own,
    /// draws the witnesses of the placement test as this one does: the
    /// negative edge on half a sixteenth (column 44 of 64 in pixel column
    /// 1, not 45) and the three right edges that the other order of the
    /// sum would put a sixteenth off. The random lists reach such edges
    /// too seldom to hold either renderer to them (granskning 0030).
    #[test]
    fn spec_d_3_2_the_witnesses_draw_the_same_in_m3() {
        // 64 columns, no two alike.
        let mut sheet = RgbaImage::new(64, 2);
        for (i, p) in sheet.data.chunks_exact_mut(4).enumerate() {
            p.copy_from_slice(&[
                (i % 64 * 4) as u8,
                (i % 64 * 9) as u8,
                (i / 64 * 200) as u8,
                255,
            ]);
        }
        let mut images = ImageCache::empty(1);
        assert!(images.set_decoded(1, sheet.clone()));
        for (x, w, scale) in [
            (-12.875f32, 20.0f32, 1.25f32),
            (35.156, 3.669, 1.25),
            (172.275, 32.2, 1.25),
            (155.415, 40.46, 1.75),
        ] {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.sprite(x, 1.0, w, 6.0, 1, [0, 0, 64, 2], 0).unwrap();
            dl.sprite(x + w, 9.0, w, 6.0, 1, [0, 0, 64, 2], 1).unwrap();
            dl.end().unwrap();
            same_as_m3(dl.bytes(), 420, 30, scale, &images);
        }
        // And the first of them by hand, in this renderer: pixel column 1
        // takes column 44.
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.sprite(-12.875, 0.0, 20.0, 4.0, 1, [0, 0, 64, 2], 0)
            .unwrap();
        dl.end().unwrap();
        let mut text = TextEngine::new();
        let img = render(dl.bytes(), 16, 4, 1.25, &mut text, &images)
            .unwrap()
            .image;
        assert_eq!(img.pixel(1, 0).unwrap(), sheet.pixel(44, 0).unwrap());
    }

    /// A small PNG with every kind of alpha.
    pub(crate) fn test_picture() -> Vec<u8> {
        let mut img = RgbaImage::new(9, 7);
        for (i, p) in img.data.chunks_exact_mut(4).enumerate() {
            let a = [255u8, 0, 128, 1, 254, 77][i % 6];
            p.copy_from_slice(&[(i * 29) as u8, (i * 53) as u8, (i * 91) as u8, a]);
        }
        img.encode_png().unwrap()
    }

    /// A random list over a `w` × `h` logical window: rectangles (whole
    /// pixels, halves and anything, plain and rounded, opaque, translucent
    /// and invisible), nested plain and rounded clips with their pops,
    /// text in three styles, images in three fits, filled and stroked paths,
    /// and sprites: any source rectangle of the picture in any mirroring,
    /// and now and then one the list lies about (SPEC-D.3.4).
    pub(crate) fn random_list(g: &mut Gen, styles: &[u16], w: f32, h: f32) -> Vec<u8> {
        const TEXTS: [&str; 4] = [
            "Vy ritar text",
            "Lägesrapport: allt grönt",
            "0x2F5B rect 12 x 7",
            "ä",
        ];
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        let mut depth = 0;
        for _ in 0..(5 + g.below(50)) {
            match g.below(23) {
                0..=6 => {
                    let radius = if g.below(5) < 3 { 0.0 } else { g.length(14.0) };
                    let (x, y) = (g.coord(w), g.coord(h));
                    let (rw, rh) = (g.length(w), g.length(h));
                    dl.rect(x, y, rw, rh, radius, g.color()).unwrap();
                }
                7..=9 if depth < 8 => {
                    let radius = if g.below(5) < 3 { 0.0 } else { g.length(16.0) };
                    let (x, y) = (g.coord(w), g.coord(h));
                    let (cw, ch) = (g.length(w), g.length(h));
                    dl.clip_push(x, y, cw, ch, radius).unwrap();
                    depth += 1;
                }
                10..=11 if depth > 0 => {
                    dl.clip_pop().unwrap();
                    depth -= 1;
                }
                12..=14 => {
                    let style = styles[g.below(styles.len() as u64) as usize];
                    let max_w = [0.0, 30.0, 80.0][g.below(3) as usize];
                    let text = TEXTS[g.below(4) as usize];
                    dl.text(g.coord(w), g.coord(h), max_w, style, text.as_bytes())
                        .unwrap();
                }
                15..=16 => {
                    let fit = [Fit::Cover, Fit::Contain, Fit::Stretch][g.below(3) as usize];
                    let (x, y) = (g.coord(w), g.coord(h));
                    dl.image(x, y, g.length(w), g.length(h), 1, fit).unwrap();
                }
                20..=22 => {
                    // The picture is 9 x 7 (`test_picture`).
                    let (sx, sy) = (g.below(9) as u16, g.below(7) as u16);
                    let (sw, sh) = (
                        1 + g.below(9 - u64::from(sx)),
                        1 + g.below(7 - u64::from(sy)),
                    );
                    let mut src = [sx, sy, sw as u16, sh as u16];
                    let mut flags = g.below(4) as u8;
                    let mut id = 1;
                    match g.below(24) {
                        0 => src[2] += 9,
                        1 => src[3] = 0,
                        2 => flags |= 4 << g.below(6),
                        3 => id = 2,
                        _ => {}
                    }
                    // Now and then an edge on half a sixteenth of a pixel,
                    // left of and above the canvas too: where the rounding
                    // of SPEC-D.3.2 (a half towards plus infinity) shows.
                    let half = |g: &mut Gen, max: f32| {
                        let odd = (1 + 2 * g.below(2 * max as u64 + 40)) as f32;
                        let part = [32.0, 64.0][g.below(2) as usize];
                        odd / part - 12.0
                    };
                    let (x, y) = match g.below(4) {
                        0 => (half(g, w), half(g, h)),
                        _ => (g.coord(w), g.coord(h)),
                    };
                    dl.sprite(x, y, g.length(w), g.length(h), id, src, flags)
                        .unwrap();
                }
                17 => {
                    let stroke = if g.below(2) == 0 { 0.0 } else { 1.5 };
                    let (x, y) = (g.coord(w), g.coord(h));
                    let cmds = [
                        PathCmd::MoveTo(x, y),
                        PathCmd::LineTo(x + g.length(30.0), y + g.length(5.0)),
                        PathCmd::QuadTo {
                            ctrl: (x + 20.0, y + 30.0),
                            to: (x + g.length(10.0), y + g.length(25.0)),
                        },
                        PathCmd::Close,
                    ];
                    dl.path(g.color(), stroke, &cmds).unwrap();
                }
                _ => {
                    // Whole-pixel rectangles at scale 1 and 2 hit the direct fill.
                    let (x, y) = (g.below(w as u64 + 4) as f32 - 2.0, g.below(h as u64) as f32);
                    let (rw, rh) = ((1 + g.below(40)) as f32, (1 + g.below(20)) as f32);
                    dl.rect(x, y, rw, rh, 0.0, g.color()).unwrap();
                }
            }
        }
        for _ in 0..depth {
            dl.clip_pop().unwrap();
        }
        dl.end().unwrap();
        dl.bytes().to_vec()
    }

    /// Render with the new rasterizer and the M3 one; same pixels, same report.
    fn same_as_m3(bytes: &[u8], w: u32, h: u32, scale: f32, images: &ImageCache) {
        let style = |t: &mut TextEngine| {
            [
                t.style(vy_abi::font::SANS, 11.0, 400, 0x2221_1FFF).unwrap(),
                t.style(vy_abi::font::SERIF, 14.0, 700, 0x3366_9980)
                    .unwrap(),
                t.style(vy_abi::font::MONO, 9.0, 400, 0xD64B_2FFF).unwrap(),
            ]
        };
        let (mut a, mut b) = (TextEngine::new(), TextEngine::new());
        style(&mut a);
        style(&mut b);
        let new = render(bytes, w, h, scale, &mut a, images).unwrap();
        let old = crate::raster_reference::render(bytes, w, h, scale, &mut b, images).unwrap();
        let (n, o) = (new.report, old.report);
        assert_eq!(
            (n.truncated, n.ops_done, n.units, n.budget),
            (o.truncated, o.ops_done, o.units, o.budget),
            "report at {w}x{h}@{scale}"
        );
        if new.image.data != old.image.data {
            let differ = new
                .image
                .data
                .chunks_exact(4)
                .zip(old.image.data.chunks_exact(4))
                .position(|(p, q)| p != q)
                .unwrap();
            panic!(
                "{w}x{h}@{scale}: first differing pixel ({}, {}): {:?} vs M3 {:?}",
                differ % w as usize,
                differ / w as usize,
                &new.image.data[differ * 4..differ * 4 + 4],
                &old.image.data[differ * 4..differ * 4 + 4],
            );
        }
    }

    /// SPEC-2.1.5, SPEC-13.2.1, SPEC-5.3.3: the fast paths change speed and
    /// nothing else. Hundreds of random lists, every op kind under nested
    /// plain and rounded clips at four scales, give the same bytes and the
    /// same budget report as the M3 rasterizer, which drew the goldens.
    #[test]
    fn fast_paths_draw_what_m3_drew() {
        let _serial = crate::tests::serial();
        let mut images = ImageCache::from_bytes(vec![test_picture()]);
        images.decode(1).unwrap();
        let mut g = Gen(0x2545_F491_4F6C_DD1D);
        let mut styles_engine = TextEngine::new();
        let styles = [
            styles_engine
                .style(vy_abi::font::SANS, 11.0, 400, 0)
                .unwrap(),
            styles_engine
                .style(vy_abi::font::SERIF, 14.0, 700, 0)
                .unwrap(),
            styles_engine
                .style(vy_abi::font::MONO, 9.0, 400, 0)
                .unwrap(),
        ];
        for case in 0..400 {
            let (w, h) = [(97u32, 61u32), (64, 64), (128, 40)][case % 3];
            let scale = [1.0f32, 2.0, 1.5, 0.75][(case / 3) % 4];
            let bytes = random_list(&mut g, &styles, w as f32 / scale, h as f32 / scale);
            same_as_m3(&bytes, w, h, scale, &images);
        }
    }

    /// SPEC-11.3.2, SPEC-2.1.5: a path is drawn the same whatever was
    /// built before it, by `render`, by the M3 rasterizer and by the
    /// window's renderer in one band and in four. One that begins with a
    /// line or a curve begins at (0, 0), which is what the code does and
    /// no sentence of the spec says (SPEC-C.1.2 gives the coding only;
    /// review 0042:3). Right after something that was built and never
    /// drawn (a path off the canvas, a path of one point, a rounded
    /// rectangle with no width) it used to have no first point at all:
    /// `render` stopped in tiny-skia, filled in any build and stroked in
    /// a debug one, and the window measured the op short and drew it cut.
    /// The nightly fuzzer found the first of these
    /// (`fuzz/artifacts/display_list/curve-first-after-a-path-not-drawn`).
    #[test]
    fn a_path_without_a_move_to_begins_at_the_origin() {
        use crate::renderer::{RasterPath, Renderer};
        #[derive(Clone, Copy)]
        enum Before {
            Path(&'static [PathCmd]),
            /// Seen, on half a pixel, and no shape (review 0042:1).
            RoundOfNoWidth,
        }
        const CURVE_FIRST: &[PathCmd] = &[
            PathCmd::QuadTo {
                ctrl: (30.0, 4.0),
                to: (40.0, 30.0),
            },
            PathCmd::LineTo(10.0, 34.0),
        ];
        const LINE_FIRST: &[PathCmd] = &[
            PathCmd::LineTo(44.0, 12.0),
            PathCmd::LineTo(20.0, 36.0),
            PathCmd::Close,
            PathCmd::QuadTo {
                ctrl: (50.0, 30.0),
                to: (56.0, 8.0),
            },
        ];
        const CURVE_FROM_THE_ORIGIN: &[PathCmd] = &[
            PathCmd::MoveTo(0.0, 0.0),
            PathCmd::QuadTo {
                ctrl: (30.0, 4.0),
                to: (40.0, 30.0),
            },
            PathCmd::LineTo(10.0, 34.0),
        ];
        const OFF_CANVAS: &[PathCmd] = &[
            PathCmd::MoveTo(500.0, 500.0),
            PathCmd::LineTo(600.0, 520.0),
            PathCmd::LineTo(550.0, 600.0),
        ];
        const ONE_POINT: &[PathCmd] = &[PathCmd::MoveTo(5.0, 5.0)];
        let _serial = crate::tests::serial();
        let images = ImageCache::empty(0);
        let list = |before: &[Before], cmds: &[PathCmd], stroke: f32| {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.rect(0.0, 0.0, 64.0, 44.0, 0.0, 0xFFFF_FFFF).unwrap();
            for b in before {
                match *b {
                    Before::Path(p) => dl.path(0x1144_88FF, stroke, p).unwrap(),
                    Before::RoundOfNoWidth => {
                        dl.rect(10.5, 5.0, 0.0, 10.0, 3.0, 0x1144_88FF).unwrap()
                    }
                }
            }
            dl.path(0xD64B_2FFF, stroke, cmds).unwrap();
            dl.end().unwrap();
            dl.bytes().to_vec()
        };
        // The picture and the report of `render`, which the M3 rasterizer
        // and the window's renderer must give too.
        let draw = |bytes: &[u8], w: u32, h: u32, scale: f32, what: &str| {
            same_as_m3(bytes, w, h, scale, &images);
            let mut text = TextEngine::new();
            let want = render(bytes, w, h, scale, &mut text, &images).unwrap();
            for bands in [1, 4] {
                let mut window = Renderer::with_bands(bands);
                // Twice: a frame drawn whole, and the same frame again.
                for frame in 0..2 {
                    let report = window
                        .render(bytes, w, h, scale, &mut text, &images)
                        .unwrap_or_else(|e| panic!("{what}, {bands} band(s): {e:?}"));
                    assert_eq!(
                        window.path(),
                        RasterPath::Fast,
                        "{what}, {bands} band(s): {:?}",
                        window.fell_back()
                    );
                    assert_eq!(report, want.report, "{what}, {bands} band(s)");
                    assert!(
                        window.image().data == want.image.data,
                        "{what}, {bands} band(s), frame {frame}: the window draws another picture"
                    );
                }
            }
            want.image.data
        };
        let befores: [&[Before]; 5] = [
            &[Before::Path(OFF_CANVAS)],
            &[Before::Path(ONE_POINT)],
            &[Before::RoundOfNoWidth],
            &[
                Before::Path(OFF_CANVAS),
                Before::Path(ONE_POINT),
                Before::Path(OFF_CANVAS),
            ],
            &[Before::RoundOfNoWidth, Before::Path(OFF_CANVAS)],
        ];
        for (w, h, scale) in [(64u32, 44u32, 1.0f32), (96, 66, 1.5), (128, 88, 2.0)] {
            for stroke in [0.0, 2.0] {
                let what = |name: &str| format!("{name}, {w}x{h}@{scale}, stroke {stroke}");
                let blank = draw(&list(&[], OFF_CANVAS, stroke), w, h, scale, &what("blank"));
                for (name, cmds) in [("curve first", CURVE_FIRST), ("line first", LINE_FIRST)] {
                    let want = draw(&list(&[], cmds, stroke), w, h, scale, &what(name));
                    assert!(want != blank, "{}: the path draws something", what(name));
                    for (k, before) in befores.iter().enumerate() {
                        let name = what(&format!("{name} after what is not drawn ({k})"));
                        let got = draw(&list(before, cmds, stroke), w, h, scale, &name);
                        assert!(got == want, "{name}: another picture than alone");
                    }
                }
                // And (0, 0) is where it begins.
                assert!(
                    draw(
                        &list(&[Before::Path(OFF_CANVAS)], CURVE_FIRST, stroke),
                        w,
                        h,
                        scale,
                        &what("curve first")
                    ) == draw(
                        &list(&[], CURVE_FROM_THE_ORIGIN, stroke),
                        w,
                        h,
                        scale,
                        &what("curve from the origin")
                    ),
                    "{}: begins at the origin",
                    what("curve first")
                );
            }
        }
    }

    /// The same for frames that run out of budget, and for the frame of
    /// SPEC-13.2.1 itself.
    #[test]
    fn fast_paths_spend_the_budget_m3_spent() {
        let _serial = crate::tests::serial();
        let images = ImageCache::empty(0);
        // Full-canvas translucent fills under a plain clip, and under a
        // rounded one, until the budget stops the frame.
        for radius in [0.0, 6.0] {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.clip_push(3.5, 2.0, 1200.0, 790.0, radius).unwrap();
            for i in 0..80u32 {
                dl.rect(0.0, 0.0, 1280.0, 800.0, 0.0, 0x1020_3080 + i)
                    .unwrap();
            }
            dl.clip_pop().unwrap();
            dl.end().unwrap();
            same_as_m3(dl.bytes(), 1280, 800, 1.0, &images);
        }
        let mut t = TextEngine::new();
        let frame = crate::bench::frame_2000(&mut t, 640.0, 400.0);
        let style = |t: &mut TextEngine| crate::bench::frame_2000(t, 640.0, 400.0);
        let (mut a, mut b) = (TextEngine::new(), TextEngine::new());
        let fa = style(&mut a);
        style(&mut b);
        assert_eq!(fa.list, frame.list);
        let new = render(&frame.list, 640, 400, 1.0, &mut a, &fa.images).unwrap();
        let old = crate::raster_reference::render(&frame.list, 640, 400, 1.0, &mut b, &fa.images)
            .unwrap();
        assert_eq!(new.report.units, old.report.units);
        assert!(new.image.data == old.image.data, "frame_2000 differs");
    }
}
