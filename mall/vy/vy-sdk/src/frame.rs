//! The display list of one `vy_frame` (SPEC-5.2.3, SPEC §6.1).
//!
//! A [`Frame`] exists only between `dl_begin` and `dl_end`, so a `dl_*` call
//! outside them (SPEC-5.3.2) cannot be written. It counts opcodes and clip
//! depth as the host does and refuses locally what the host would refuse:
//! the 65 537th opcode is `DlFull` (SPEC-6.1.6), a 33rd clip push or a pop
//! without push is `DlClip` (SPEC-6.1.4), text over 65 535 bytes and a path
//! over 65 535 commands are `Arg` (SPEC-9.3.2). Nothing is sent to the host
//! for a refused call, and a call the host refuses (every `dl_*` import
//! returns its status, SPEC-5.2.3) is not counted as an opcode either, so
//! `vy_frame` reports exactly what the list holds (SPEC-5.1.2).

use crate::api::text_measure;
use crate::error::{check, check64, VyError};
use crate::raw::{self, pl};
use crate::sem::Sem;
use crate::{from_x100, Color, Rect, ResourceId, Size, StyleId};
use alloc::vec::Vec;
use vy_abi::limits;

/// How an image is fitted to its rectangle (SPEC-5.2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Scale uniformly to cover the rectangle; crop the overflow.
    Cover = 0,
    /// Scale uniformly to fit inside; letterbox the rest.
    Contain = 1,
    /// Scale each axis to the rectangle.
    Stretch = 2,
}

/// A rectangle of an image in the image's own pixels, from its top left
/// corner: what [`Frame::sprite`] draws from (SPEC-D.3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    /// Left.
    pub x: u16,
    /// Top.
    pub y: u16,
    /// Width, at least 1.
    pub w: u16,
    /// Height, at least 1.
    pub h: u16,
}

impl Source {
    /// The cell in column `col` and row `row` of a sheet laid out as a
    /// grid of `w` × `h` cells, counted from 0 at the top left. A cell
    /// further out than a `u16` reaches is given the last value it has,
    /// which is on no image (none is over 8192 pixels a side), so drawing
    /// it is `Arg` rather than some other cell.
    pub const fn cell(col: u16, row: u16, w: u16, h: u16) -> Self {
        Self {
            x: col.saturating_mul(w),
            y: row.saturating_mul(h),
            w,
            h,
        }
    }
}

/// How [`Frame::sprite`] mirrors its source (SPEC-D.3.3). The only way to
/// mirror: a rectangle with a negative width draws nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mirror {
    /// As the image is.
    #[default]
    None = 0,
    /// Left for right.
    X = 1,
    /// Top for bottom.
    Y = 2,
    /// Both: the source turned half a turn.
    Both = 3,
}

/// A path for [`Frame::path`], encoded as the 9-byte commands of SPEC-C.1.2.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    bytes: Vec<u8>,
    cmds: usize,
}

impl Path {
    /// An empty path.
    pub fn new() -> Self {
        Self::default()
    }

    fn cmd(&mut self, t: u8, a: f32, b: f32) {
        self.bytes.push(t);
        self.bytes.extend_from_slice(&a.to_le_bytes());
        self.bytes.extend_from_slice(&b.to_le_bytes());
        self.cmds += 1;
    }

    /// Start a new subpath at `(x, y)`.
    pub fn move_to(&mut self, x: f32, y: f32) -> &mut Self {
        self.cmd(0, x, y);
        self
    }

    /// Straight segment to `(x, y)`.
    pub fn line_to(&mut self, x: f32, y: f32) -> &mut Self {
        self.cmd(1, x, y);
        self
    }

    /// Quadratic segment to `(x, y)` with control point `(cx, cy)`; two
    /// commands on the wire (SPEC-C.1.2).
    pub fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) -> &mut Self {
        self.cmd(2, x, y);
        self.cmd(2, cx, cy);
        self
    }

    /// Close the current subpath.
    pub fn close(&mut self) -> &mut Self {
        self.cmd(3, 0.0, 0.0);
        self
    }

    /// Commands on the wire.
    pub fn len(&self) -> usize {
        self.cmds
    }

    /// True when no command was added.
    pub fn is_empty(&self) -> bool {
        self.cmds == 0
    }

    /// The encoded bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Empty the path and keep its buffer: a page that draws hundreds of
    /// paths a frame builds them all in one `Path` and allocates nothing.
    pub fn clear(&mut self) {
        self.bytes.clear();
        self.cmds = 0;
    }
}

/// The display list being built for the current `vy_frame`.
///
/// Only the export glue creates one (see [`crate::App::frame`]), so a page
/// cannot open a list outside `vy_frame` (SPEC-5.3.2, SPEC-6.1.2); native
/// tests run a page's frame with `vy_sdk::mock::run_frame`. `sem` registers
/// the semantic tree alongside (SPEC-10.1.1).
pub struct Frame {
    ops: u32,
    clip_depth: u32,
    /// The semantic tree of this frame.
    pub sem: Sem,
}

impl Frame {
    /// `dl_begin`: start a new display list (SPEC-6.1.2). The host refuses
    /// a `dl_begin` while a list is open (SPEC-5.3.2), which a `Frame` built
    /// by the export glue never does; the status is therefore not surfaced.
    pub(crate) fn begin() -> Self {
        // SAFETY: no arguments.
        let _ = unsafe { raw::dl_begin() };
        Self {
            ops: 0,
            clip_depth: 0,
            sem: Sem::new(),
        }
    }

    /// `dl_end`: close the list. Returns the opcode count `vy_frame` reports
    /// (SPEC-5.1.2); `DlClip` if clip pushes were left open (SPEC-6.1.4),
    /// in which case the host closed the list anyway.
    pub(crate) fn end(self) -> Result<u32, VyError> {
        // SAFETY: no arguments.
        check(unsafe { raw::dl_end() })?;
        if self.clip_depth != 0 {
            return Err(VyError::DlClip);
        }
        Ok(self.ops)
    }

    /// Opcodes written so far.
    pub fn ops(&self) -> u32 {
        self.ops
    }

    /// Open clip rectangles.
    pub fn clip_depth(&self) -> u32 {
        self.clip_depth
    }

    fn slot(&mut self) -> Result<(), VyError> {
        if self.ops >= limits::MAX_OPS_PER_FRAME {
            return Err(VyError::DlFull);
        }
        Ok(())
    }

    /// `dl_rect`: a rectangle with rounded corners of `radius`.
    pub fn rect(&mut self, r: Rect, radius: f32, color: Color) -> Result<(), VyError> {
        self.slot()?;
        // SAFETY: no pointers.
        check(unsafe { raw::dl_rect(r.x, r.y, r.w, r.h, radius, color.as_i32()) })?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_text`: shape and wrap `text` at `max_w` from `(x, y)`; returns the
    /// laid-out width and height in logical pixels (SPEC-5.2.4, SPEC-6.4.3),
    /// so the next element can follow on the same line or below. `max_w <= 0`
    /// means no wrapping.
    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        max_w: f32,
        style: StyleId,
        text: &str,
    ) -> Result<Size, VyError> {
        self.slot()?;
        if text.len() > limits::MAX_TEXT_BYTES as usize {
            return Err(VyError::Arg);
        }
        let (p, l) = pl(text.as_bytes());
        // SAFETY: `p` is valid for `l` bytes during the call.
        let packed = check64(unsafe { raw::dl_text(x, y, max_w, style.0, p, l) })?;
        self.ops += 1;
        Ok(Size {
            w: from_x100((packed >> 32) as i32),
            h: from_x100(packed as i32),
        })
    }

    /// One line of `text` in the middle of `r`, across and down: measured
    /// with `text_measure`, drawn unwrapped with [`Frame::text`]; returns
    /// its size. A text wider than `r` sticks out equally on both sides.
    /// For the label of a control a page draws itself: a button, a tab, a
    /// cell, a badge.
    pub fn text_centred(&mut self, r: Rect, style: StyleId, text: &str) -> Result<Size, VyError> {
        let size = text_measure(style, 0.0, text)?;
        self.text(
            r.x + (r.w - size.w) / 2.0,
            r.y + (r.h - size.h) / 2.0,
            0.0,
            style,
            text,
        )
    }

    /// `dl_image`: draw resource `id` fitted into `r` (SPEC-5.2.3). Id 0 is
    /// the module itself and never an image (SPEC-4.5.1); an id the package
    /// has no image for is `Resource`.
    pub fn image(&mut self, r: Rect, id: ResourceId, fit: Fit) -> Result<(), VyError> {
        self.slot()?;
        if id.0 == 0 {
            return Err(VyError::Resource);
        }
        // SAFETY: no pointers.
        check(unsafe { raw::dl_image(r.x, r.y, r.w, r.h, i32::from(id.0), fit as i32) })?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_sprite`: draw the rectangle `src` of image `id` stretched over
    /// `r`, each pixel of `r` taking the colour of one pixel of `src`
    /// (SPEC-D.3.2), mirrored as `mirror` says. A rectangle that reaches
    /// outside the image is `Arg` and nothing is drawn (SPEC-D.2.2).
    ///
    /// This is ABI 1.1: a page that calls it says `"abi": "1.1"` in its
    /// manifest (SPEC-4.3.4), and a client older than that shows the
    /// manifest's `fallback` instead of the page.
    pub fn sprite(
        &mut self,
        r: Rect,
        id: ResourceId,
        src: Source,
        mirror: Mirror,
    ) -> Result<(), VyError> {
        self.slot()?;
        if id.0 == 0 {
            return Err(VyError::Resource);
        }
        // SAFETY: no pointers.
        check(unsafe {
            raw::dl_sprite(
                r.x,
                r.y,
                r.w,
                r.h,
                i32::from(id.0),
                i32::from(src.x),
                i32::from(src.y),
                i32::from(src.w),
                i32::from(src.h),
                mirror as i32,
            )
        })?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_picture`: draw the rectangle `src` of image `id` over `r`,
    /// filtered: smooth at any size, where [`Frame::sprite`] and
    /// [`Frame::image`] take one pixel for each and turn a painted picture
    /// jagged (SPEC-L.35). `tint` is laid over every pixel: white is the
    /// picture as it is, white with half the alpha is the picture half
    /// faded in, a grey one a picture that rests. A rectangle that reaches
    /// outside the image is `Arg` and nothing is drawn (SPEC-L.34.2).
    ///
    /// The picture lands on whole pixels, so one that glides moves a pixel
    /// at a time. Ship it at the largest size it is drawn at: shrunk to
    /// less than a quarter of its own, it leaves pixels out. ABI 1.9.
    pub fn picture(
        &mut self,
        r: Rect,
        id: ResourceId,
        src: Source,
        tint: Color,
    ) -> Result<(), VyError> {
        self.slot()?;
        if id.0 == 0 {
            return Err(VyError::Resource);
        }
        // SAFETY: no pointers.
        check(unsafe {
            raw::dl_picture(
                r.x,
                r.y,
                r.w,
                r.h,
                i32::from(id.0),
                i32::from(src.x),
                i32::from(src.y),
                i32::from(src.w),
                i32::from(src.h),
                tint.as_i32(),
            )
        })?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_scene`: the 3D layer's scene (SPEC-D.5.3), first in the list:
    /// after any other op it is `DlState` (SPEC-D.4.2). ABI 1.1.
    pub fn scene(&mut self, scene: &crate::m3::Scene) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::scene(scene)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_mesh`: draws `model` in the 3D layer (SPEC-D.5.4), right after
    /// the scene or another mesh (SPEC-D.4.2). At most 4 096 a frame, a
    /// million triangles and a million vertices, past which it is `DlFull`
    /// (SPEC-D.4.3). What it costs is the client's own (SPEC-D.4.5): Vy's
    /// charges 8 fuel a triangle (SPEC-9.3.4). ABI 1.1.
    pub fn mesh(
        &mut self,
        model: crate::m3::ModelId,
        mesh: &crate::m3::Mesh,
    ) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::mesh(model, mesh)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_look`: the 3D layer in linear light, with an exposure, a glow
    /// and a filmic curve (SPEC-H.2.2), after the scene and the meshes and
    /// before the lights and the glass (SPEC-H.2.1). ABI 1.5.
    pub fn look(&mut self, look: &crate::m3::Look) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::look(look)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_light`: a point light (SPEC-H.2.3), after the scene, the meshes
    /// and the look, and before the glass (SPEC-H.2.1); at most 16 a frame,
    /// past which it is `DlFull`. ABI 1.5.
    pub fn light(&mut self, light: &crate::m3::Light) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::light(light)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_glass`: draws `model` see-through or adding its light
    /// (SPEC-H.2.4), last in the 3D layer (SPEC-H.2.1); it counts as a mesh
    /// against the limits of [`Frame::mesh`]. ABI 1.5.
    pub fn glass(
        &mut self,
        model: crate::m3::ModelId,
        glass: &crate::m3::Glass,
    ) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::glass(model, glass)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_shade`: how light falls in the layer, the shadow in corners,
    /// soft shadows, sharp images and the sun's shafts (SPEC-I.2.2), after
    /// the look and the lights and before the glass (SPEC-I.2.1); it needs
    /// a [`Frame::look`]. ABI 1.6.
    pub fn shade(&mut self, shade: &crate::m3::Shade) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::shade(shade)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_grade`: how the picture is finished after the curve, its
    /// saturation, contrast, warmth, darker corners and sharpness
    /// (SPEC-I.2.3), after
    /// the shade and before the reliefs and the glass (SPEC-I.2.1); it
    /// needs a [`Frame::look`]. ABI 1.6.
    pub fn grade(&mut self, grade: &crate::m3::Grade) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::grade(grade)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_relief`: the image's alpha is a height `depth` deep, and every
    /// lit mesh with the image is drawn with it (SPEC-I.2.4, SPEC-I.3.6),
    /// after the grade and before the glass (SPEC-I.2.1); one an image, at
    /// most 64 a frame, and it needs a [`Frame::look`]. ABI 1.6.
    pub fn relief(&mut self, relief: &crate::m3::Relief) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::relief(relief)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_toon`: the layer drawn as a drawing, in tones with ink lines
    /// (SPEC-L.6.2, SPEC-L.7), after the reliefs and before the bent
    /// models and the glass (SPEC-L.6.1); at most one, and it needs a
    /// [`Frame::look`]. ABI 1.9.
    pub fn toon(&mut self, toon: &crate::m3::Toon) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::toon(toon)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_focus`: the layer sharp at a distance from the eye and soft
    /// before and behind it, as through a camera's lens (SPEC-L.8.2,
    /// SPEC-L.9), after the drawing style and before the bent models and
    /// the glass (SPEC-L.8.1); at most one, and it needs a [`Frame::look`].
    /// ABI 1.9.
    pub fn focus(&mut self, focus: &crate::m3::Focus) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::focus(focus)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_rim`: the lit meshes with the image get a light edge in the
    /// sun's colour where they turn away from the eye with the sun behind
    /// them (SPEC-L.10.2, SPEC-L.11), after the focus and before the bent
    /// models and the glass (SPEC-L.10.1); one an image, at most 64 a
    /// frame, and it needs a [`Frame::look`]. ABI 1.9.
    pub fn rim(&mut self, rim: &crate::m3::Rim) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::rim(rim)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_air`: the fog and the haze towards the sun thinned out with
    /// height (SPEC-L.12.2, SPEC-L.13), after the rims and before the bent
    /// models and the glass (SPEC-L.12.1); at most one, and it needs a
    /// [`Frame::look`]. ABI 1.9.
    pub fn air(&mut self, air: &crate::m3::Air) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::air(air)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_matter`: the lit meshes with an image get a map, a second image
    /// whose red says where they shine and whose blue where they glow
    /// (SPEC-L.18.2, SPEC-L.19), after the air and before the bent models
    /// (SPEC-L.18.1); one an image, at most 64 a frame, and it needs a
    /// [`Frame::look`]. ABI 1.9.
    pub fn matter(&mut self, matter: &crate::m3::Matter) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::matter(matter)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_cut`: where an image's alpha is below the edge, the meshes with
    /// the image have holes, in the picture and in their shadow
    /// (SPEC-L.20.2, SPEC-L.21), after the [`Frame::matter`] and before
    /// the bent models (SPEC-L.20.1); one an image, at most 64 a frame. It
    /// needs no [`Frame::look`]. ABI 1.9.
    pub fn cut(&mut self, cut: &crate::m3::Cut) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::cut(cut)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_mirror`: the water mirrors what stands above its plane, not
    /// the sky alone (SPEC-L.22.2, SPEC-L.23), after the [`Frame::cut`]
    /// and before the bent models and the water (SPEC-L.22.1); one a
    /// frame, and it needs a [`Frame::look`]. ABI 1.9.
    pub fn mirror(&mut self, mirror: &crate::m3::Mirror) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::mirror(mirror)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_far`: a second shadow map, where the scene's does not reach
    /// (SPEC-L.24.2, SPEC-L.25), after the [`Frame::mirror`] and before
    /// the bent models (SPEC-L.24.1); one a frame. It needs no
    /// [`Frame::look`]. ABI 1.9.
    pub fn far(&mut self, far: &crate::m3::Far) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::far(far)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_sheer`: the meshes with an image take the sun's light on their
    /// backs too (SPEC-L.26.2, SPEC-L.27), after the [`Frame::far`] and
    /// before the bent models (SPEC-L.26.1); one an image, at most 64 a
    /// frame, and it needs a [`Frame::look`]. ABI 1.9.
    pub fn sheer(&mut self, sheer: &crate::m3::Sheer) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::sheer(sheer)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_wind`: the vertices of the meshes with an image sway in the wind
    /// (SPEC-L.28.2, SPEC-L.29), after the [`Frame::sheer`] and before the
    /// bent models (SPEC-L.28.1); one an image, at most 64 a frame, and no
    /// [`Frame::look`] needed. ABI 1.9.
    pub fn wind(&mut self, wind: &crate::m3::Wind) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::wind(wind)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_clouds`: an image over the sun's light, so that what receives
    /// shadow has less sun where it is dark (SPEC-L.30.2, SPEC-L.31), after
    /// the [`Frame::wind`] and before the bent models (SPEC-L.30.1); one a
    /// frame, and no [`Frame::look`] needed. ABI 1.9.
    pub fn clouds(&mut self, clouds: &crate::m3::Clouds) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::clouds(clouds)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_water`: the model drawn as water, its waves at the page's time
    /// mirroring the sky and the sun (SPEC-L.14.2, SPEC-L.15), after the
    /// bent models and before the glass (SPEC-L.14.1); at most 16 a frame,
    /// each counted as a mesh, and it needs a [`Frame::look`]. ABI 1.9.
    pub fn water(
        &mut self,
        model: crate::m3::ModelId,
        water: &crate::m3::Water,
    ) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::water(model, water)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_many`: the model drawn once for each instance, with the
    /// instance's matrix and tint and `many`'s image, gloss and flags
    /// (SPEC-L.16.2, SPEC-L.17), where a bent model may stand
    /// (SPEC-L.16.1); 1 to 4 096 instances, at most 65 536 a frame, each
    /// counted with the model's triangles and vertices. ABI 1.9.
    pub fn many(
        &mut self,
        model: crate::m3::ModelId,
        many: &crate::m3::Many,
    ) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::many(model, many)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_bend`: a model with a skin ([`crate::m3::upload_skin`]) drawn as
    /// `mesh` would draw it, with each vertex bent by its joints' matrices
    /// (SPEC-L.2.2, SPEC-L.3.1), one for each of the model's joints. After
    /// the meshes, the look, the lights, the shade, the grade and the
    /// reliefs, and before the glass (SPEC-L.2.3). ABI 1.9.
    pub fn bend(
        &mut self,
        model: crate::m3::ModelId,
        mesh: &crate::m3::Mesh,
        joints: &[[f32; 12]],
    ) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::bend(model, mesh, joints)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_sparks`: 1 to 16 384 squares facing the eye, drawn as glass in
    /// their order with `look`'s image, tint and blending, each with its
    /// colour's alpha (SPEC-L.4.1, SPEC-L.5.1, SPEC-L.5.3). Among the
    /// glass, in any order with it (SPEC-L.4.3); at most 65 536 a frame.
    /// ABI 1.9.
    pub fn sparks(
        &mut self,
        look: &crate::m3::Sparks,
        sparks: &[crate::m3::Spark],
    ) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::sparks(look, sparks)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_trail`: a band facing the eye through 2 to 256 points, drawn as
    /// glass with `look`'s image along it (SPEC-L.4.2, SPEC-L.5.2,
    /// SPEC-L.5.3), for the trace of a sword or a spell. Among the glass
    /// (SPEC-L.4.3). ABI 1.9.
    pub fn trail(
        &mut self,
        look: &crate::m3::Trail,
        points: &[crate::m3::TrailPoint],
    ) -> Result<(), VyError> {
        self.slot()?;
        crate::m3::trail(look, points)?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_path`: fill (`stroke_w == 0`) or stroke a path.
    pub fn path(&mut self, path: &Path, color: Color, stroke_w: f32) -> Result<(), VyError> {
        self.slot()?;
        if path.len() > usize::from(u16::MAX) {
            return Err(VyError::Arg);
        }
        let (p, l) = pl(path.bytes());
        // SAFETY: `p` is valid for `l` bytes during the call.
        check(unsafe { raw::dl_path(p, l, color.as_i32(), stroke_w) })?;
        self.ops += 1;
        Ok(())
    }

    /// `dl_clip_push`: everything until the matching pop is clipped to `r`
    /// with corners rounded by `radius` (SPEC-5.2.3, SPEC-6.1.4; at most 32
    /// deep). A radius of 0 is a plain rectangle.
    pub fn clip_push(&mut self, r: Rect, radius: f32) -> Result<(), VyError> {
        self.slot()?;
        if self.clip_depth >= limits::MAX_CLIP_DEPTH {
            return Err(VyError::DlClip);
        }
        // SAFETY: no pointers.
        check(unsafe { raw::dl_clip_push(r.x, r.y, r.w, r.h, radius) })?;
        self.clip_depth += 1;
        self.ops += 1;
        Ok(())
    }

    /// `dl_clip_pop` (SPEC-6.1.4; without a push it is `DlClip`).
    pub fn clip_pop(&mut self) -> Result<(), VyError> {
        self.slot()?;
        if self.clip_depth == 0 {
            return Err(VyError::DlClip);
        }
        // SAFETY: no arguments.
        check(unsafe { raw::dl_clip_pop() })?;
        self.clip_depth -= 1;
        self.ops += 1;
        Ok(())
    }

    /// Register a container node in the semantic tree and run `f` with it as
    /// the parent of every node `f` registers (SPEC-10.1.1), drawing included.
    pub fn group<R>(
        &mut self,
        role: crate::sem::Role,
        r: Rect,
        text: &str,
        f: impl FnOnce(&mut Frame) -> Result<R, VyError>,
    ) -> Result<R, VyError> {
        self.sem.begin(role, r, text)?;
        let result = f(self);
        self.sem.end();
        result
    }

    /// Run `f` with `r` (corners rounded by `radius`) as clip, popping
    /// afterwards even when `f` fails.
    pub fn clipped<R>(
        &mut self,
        r: Rect,
        radius: f32,
        f: impl FnOnce(&mut Frame) -> Result<R, VyError>,
    ) -> Result<R, VyError> {
        self.clip_push(r, radius)?;
        let result = f(self);
        self.clip_pop()?;
        result
    }
}
