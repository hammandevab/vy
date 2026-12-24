//! The window's GPU path (spec-fråga 66): the display list drawn with
//! OpenGL 3.3 core or OpenGL ES 3.0 through the crate's GL interface
//! ([`crate::gles`]), on a context the shell makes current (SPEC-9.1.2:
//! only the main process has one) and gives through `glow`, or that the
//! web view's core gives through WebGL 2 (docs/webb/W3.md).
//!
//! What is drawn comes from the same resolution as the CPU path
//! ([`crate::Renderer`]): the text runs resolved to positioned glyphs, the
//! dry pass's budget report and every op's footprint. Every drawing op
//! becomes one or more instances of one quad, in list order, drawn by one
//! shader (SPEC-6.1.3: later over earlier; the GPU blends in submission
//! order):
//!
//! - **Rectangles**: exact area coverage for a plain one, a signed
//!   distance for a rounded one.
//! - **Clips**: a table of every `CLIP_PUSH` of the frame (a float
//!   texture), each with its parent; an instance names its innermost
//!   clip and the shader multiplies the coverage of the whole chain, as
//!   the reference multiplies masks: a plain clip by the same whole-pixel
//!   rounding as the reference's (`exact_pixels`), a rounded one by its
//!   signed distance.
//! - **Text**: the glyph bitmaps the CPU path rasterized (swash, via
//!   [`crate::TextEngine`]), packed into an R8 atlas once per glyph and
//!   fetched texel for texel at the reference's integer positions.
//! - **Images**: one texture per decoded resource, sampled nearest with
//!   the reference's mapping.
//! - **Filled polygons**: a path that is one contour of lines, with two
//!   edges across every sub-row (any convex polygon), is filled by the
//!   shader from a table of its edges (an integer texture): the
//!   reference's own scan conversion done for the fragment's pixel, to
//!   the same byte of coverage ([`crate::fill`]). Nothing of it is
//!   rasterized on the CPU.
//! - **Other paths** (curves, strokes, several contours): rasterized on
//!   the CPU by tiny-skia into coverage, packed into a per-frame R8
//!   texture.
//!
//! The result is the reference's picture within the tolerance of
//! SPEC-11.3.2 (anti-aliased edges and float blending), never byte for
//! byte; the conformance suite stays on the reference. A frame the
//! pipeline cannot draw ([`GlError::Unsupported`]: a colour glyph, an image
//! larger than the textures, a full atlas) is drawn by the CPU path and
//! uploaded instead.

use crate::fill::{self, Edge};
use crate::gles::{self, Stopwatch};
use crate::image::{ImageCache, RgbaImage};
use crate::picture::PicturePlace;
use crate::raster::{self, Pixels};
use crate::renderer::Resolved;
use cosmic_text::{CacheKey, SwashContent, SwashImage};
use std::collections::HashMap;
use tiny_skia::{Color, FillRule, Mask, Paint, PathBuilder, Pixmap, Stroke, Transform};
use vy_dl::{Op, PathCmd};

/// Why the GL path did not draw.
#[derive(Debug, PartialEq)]
pub enum GlError {
    /// The context cannot run the pipeline (version, shader, link,
    /// framebuffer): the window falls back to the CPU path for good.
    Setup(String),
    /// A GL error after drawing (a lost context, out of memory): the
    /// window falls back to the CPU path for good.
    Draw(String),
    /// This frame needs something the pipeline does not draw; the caller
    /// draws it on the CPU.
    Unsupported(&'static str),
    /// The display list or size is refused, as by the reference.
    Render(crate::RenderError),
}

impl std::fmt::Display for GlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Setup(e) => write!(f, "GL setup failed: {e}"),
            Self::Draw(e) => write!(f, "GL drawing failed: {e}"),
            Self::Unsupported(e) => write!(f, "not drawn by GL: {e}"),
            Self::Render(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for GlError {}

/// What the last page drawn on the GPU took: the evidence where timings
/// on a software GL say nothing about a GPU.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GlStats {
    /// Quads drawn (one per rectangle, glyph, image and path).
    pub instances: usize,
    /// Draw calls (one, plus one per change of image texture).
    pub draws: usize,
    /// Bytes handed to the GPU: instances, clip table, edge table, path
    /// coverage, new glyphs and new images.
    pub upload_bytes: usize,
    /// Glyph bitmaps added to the atlas.
    pub new_glyphs: usize,
    /// Filled polygons the shader drew from their edges.
    pub fills: usize,
    /// Paths drawn from coverage rasterized on the CPU.
    pub coverage_paths: usize,
    /// CPU time from the resolved frame to the last GL call issued:
    /// building the instances, the clip table and the paths, and the
    /// calls themselves (not the GPU's work; a software GL does its
    /// vertex work inside the calls).
    pub prepare: std::time::Duration,
    /// Of `prepare`, building the instances, the clip table and the
    /// paths: the CPU work of the pipeline itself, before any GL call.
    pub build: std::time::Duration,
}

/// Bytes per instance: quad (4 × i16, whole pixels), shape (vec4), extra
/// (vec2), colour (RGBA8), kind and clip (2 × u32).
const INSTANCE_BYTES: usize = 44;
/// Side of the glyph atlas.
const ATLAS_SIDE: i32 = 2048;
/// The least width of the texture a frame's path coverage is packed into;
/// it is wider when the canvas is.
const PATHS_SIDE: i32 = 2048;
/// How many canvas heights of rows the texture of a frame's path coverage
/// may have. A page that draws a world in perspective with whole faces
/// behind each other (`hopp`) needs up to five; a frame with more is
/// drawn by the CPU path.
const PATHS_CANVASES: i32 = 8;
/// The atlas position of a glyph whose bitmap is shorter than its
/// placement says: the reference draws nothing for it, nor does this.
const NO_BITMAP: (i32, i32) = (-1, -1);
/// Clip-table entries per texture row (two texels each).
const CLIPS_PER_ROW: usize = 1024;
/// Frames an image texture survives unused.
const IMAGE_TTL_FRAMES: u64 = 240;
/// The most bytes and the most textures of filtered pictures that stay on
/// the card after a frame that did not draw them: as much as the CPU keeps
/// ([`crate::picture::MAX_PICTURE_BYTES`]). What one frame draws is bounded
/// by its raster budget, four canvases of pictures.
const PICTURE_TEXTURE_BYTES: usize = crate::picture::MAX_PICTURE_BYTES;

const KIND_RECT: i32 = 0;
const KIND_RRECT: i32 = 1;
const KIND_GLYPH: i32 = 2;
const KIND_IMAGE: i32 = 3;
const KIND_PATH: i32 = 4;
const KIND_FILL: i32 = 5;
/// Part of an image (SPEC-D.3.1): `shape.x` names three rows of the
/// integer table (the edge table's texture): how the source column goes
/// across the quad, how the row goes down it ([`raster::SpriteWalk`]:
/// first, rest, span, step), and the quad's first pixel with the source
/// rectangle's corner in the image; `extra.x` is the flags. No float
/// chooses a texel (SPEC-D.3.2).
const KIND_SPRITE: i32 = 6;
/// Part of an image as the CPU filtered it (SPEC-L.35): the texture holds
/// the finished, premultiplied pixels, one for each of the quad's;
/// `shape.xy` is the canvas pixel its first texel lies on and the colour
/// is the tint.
const KIND_PICTURE: i32 = 7;
/// The largest span, in sixteenths of a pixel, of a sprite the shader
/// draws: with it the numerator of its quotient, a rest below the span
/// and at most 16 384 steps of at most 16 × 8192, stays within the 32
/// bits of a `uint`. A sprite larger than this (67 million pixels across)
/// is left to the CPU.
const SPRITE_MAX_SPAN: i64 = 1 << 30;
/// Edges per row of the edge table's texture (one RGBA32I texel each).
const EDGES_PER_ROW: usize = 1024;
/// How much filling the shader does for one frame: the edges it walks
/// for a pixel, summed over the frame's polygons (a polygon's edges for
/// every pixel of its footprint), per pixel of canvas. Eight
/// quadrilaterals as large as the canvas, one behind the other. A world
/// of faces in perspective is 2 to 11 (`hopp` in play at 2560 × 1080)
/// or 2 (`dockor`): this is three times the most a page here has
/// needed, and not measured on any card (granskning 0026:2). Past it a
/// polygon is drawn from coverage like any other path, which has its
/// own bound ([`PATHS_CANVASES`]): what a page can make the card do for
/// a frame is bounded by its window, as what it can make the CPU do is.
const FILL_EDGES_PER_PIXEL: u64 = 32;
/// The side of the square canvas the fills are checked on when the
/// pipeline is built ([`GlRaster::check_fills`]); the strips of the
/// check are as long as the largest canvas the fill takes.
const CHECK_SIDE: u32 = 64;

const VERTEX: &str = r#"
layout(location = 0) in ivec4 a_quad;
layout(location = 1) in vec4 a_shape;
layout(location = 2) in vec2 a_extra;
layout(location = 3) in vec4 a_color;
layout(location = 4) in uvec2 a_misc;
uniform vec2 u_size;
flat out vec4 v_shape;
flat out vec2 v_extra;
flat out vec4 v_color;
flat out ivec2 v_misc;
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    vec2 q = mix(vec2(a_quad.xy), vec2(a_quad.zw), corner);
    gl_Position = vec4(q.x / u_size.x * 2.0 - 1.0, 1.0 - q.y / u_size.y * 2.0, 0.0, 1.0);
    v_shape = a_shape;
    v_extra = a_extra;
    v_color = a_color;
    v_misc = ivec2(a_misc);
}
"#;

const FRAGMENT: &str = r#"
uniform sampler2D u_atlas;
uniform sampler2D u_paths;
uniform highp sampler2D u_clips;
uniform sampler2D u_image;
uniform highp isampler2D u_edges;
uniform float u_height;
flat in vec4 v_shape;
flat in vec2 v_extra;
flat in vec4 v_color;
flat in ivec2 v_misc;
out vec4 o_color;

float rrect(vec2 p, vec4 r, float rad) {
    vec2 c = (r.xy + r.zw) * 0.5;
    vec2 h = (r.zw - r.xy) * 0.5;
    vec2 q = abs(p - c) - h + rad;
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rad;
    return clamp(0.5 - d, 0.0, 1.0);
}

float area(vec2 p, vec4 r) {
    vec2 a = clamp(min(p + 0.5, r.zw) - max(p - 0.5, r.xy), 0.0, 1.0);
    return a.x * a.y;
}

float clipped(vec2 p, int k) {
    float cov = 1.0;
    for (int i = 0; i < 40; i++) {
        if (k <= 0) {
            break;
        }
        ivec2 at = ivec2((k % 1024) * 2, k / 1024);
        vec4 r = texelFetch(u_clips, at, 0);
        vec4 e = texelFetch(u_clips, at + ivec2(1, 0), 0);
        if (e.z < 0.5) {
            cov *= (p.x >= r.x && p.x < r.z && p.y >= r.y && p.y < r.w) ? 1.0 : 0.0;
        } else if (e.z < 1.5) {
            cov *= rrect(p, r, e.x);
        } else {
            cov = 0.0;
        }
        k = int(e.y);
    }
    return cov;
}

// The coverage, 0 to 255, of pixel `px` by the polygon whose `count`
// edges start at `first` in the edge table: `fill::coverage` in
// `fill.rs`, statement for statement. An edge is (x at its first
// sub-row in 16.16, its step a sub-row, first sub-row, last sub-row).
// MAX_EDGES and EDGES_PER_ROW are defined ahead of this source from the
// constants the table is built with.
int fill(ivec2 px, int first, int count) {
    ivec4 e[MAX_EDGES];
    for (int i = 0; i < MAX_EDGES; i++) {
        if (i >= count) {
            break;
        }
        int at = first + i;
        e[i] = texelFetch(u_edges, ivec2(at % EDGES_PER_ROW, at / EDGES_PER_ROW), 0);
    }
    int alpha = 0;
    for (int k = 0; k < 4; k++) {
        int sy = px.y * 4 + k;
        int start = 2147483647;
        int stop = -2147483647;
        for (int i = 0; i < MAX_EDGES; i++) {
            if (i >= count) {
                break;
            }
            if (e[i].z <= sy && sy <= e[i].w) {
                int x = (e[i].x + e[i].y * (sy - e[i].z) + 32768) >> 16;
                start = min(start, x);
                stop = max(stop, x);
            }
        }
        if (stop <= start) {
            continue;
        }
        int whole = 64 - (((sy & 3) + 1) >> 2);
        int fb = start & 3;
        int fe = stop & 3;
        int first_px = start >> 2;
        int last_px = stop >> 2;
        if (first_px == last_px) {
            if (px.x == first_px) {
                alpha += (fe - fb) * 16;
            }
        } else if (px.x == first_px) {
            alpha += fb == 0 ? whole : (4 - fb) * 16;
        } else if (px.x > first_px && px.x < last_px) {
            alpha += whole;
        } else if (px.x == last_px) {
            alpha += fe * 16;
        }
    }
    return clamp(alpha, 0, 255);
}

void main() {
    vec2 p = vec2(gl_FragCoord.x, u_height - gl_FragCoord.y);
    ivec2 px = ivec2(floor(p));
    vec4 c = v_color;
    // The reference's premultiplied uniform colour: (c × a × 255 + 0.5),
    // truncated.
    vec4 pm = vec4(floor(c.rgb * c.a * 255.0 + 0.5) / 255.0, c.a);
    int kind = v_misc.x;
    vec4 o;
    if (kind == 0) {
        o = pm * area(p, v_shape);
    } else if (kind == 1) {
        o = pm * rrect(p, v_shape, v_extra.x);
    } else if (kind == 2) {
        // The reference's tint, in its integers: alpha = (g × a + 127) / 255,
        // each channel (c × alpha + 127) / 255.
        int g = int(texelFetch(u_atlas, ivec2(v_shape.xy) + px - ivec2(v_extra.xy), 0).r * 255.0 + 0.5);
        ivec4 c8 = ivec4(c * 255.0 + 0.5);
        int a = (g * c8.a + 127) / 255;
        ivec3 ch = (c8.rgb * a + 127) / 255;
        o = vec4(vec3(ch), float(a)) / 255.0;
    } else if (kind == 3) {
        ivec2 sz = textureSize(u_image, 0);
        int sx = clamp(int(floor((p.x - v_shape.x) / v_shape.z)), 0, sz.x - 1);
        int sy = clamp(int(floor((p.y - v_shape.y) / v_shape.w)), 0, sz.y - 1);
        ivec4 t = ivec4(texelFetch(u_image, ivec2(sx, sy), 0) * 255.0 + 0.5);
        o = vec4(vec3((t.rgb * t.a + 127) / 255), float(t.a)) / 255.0;
    } else if (kind == 4) {
        float g = texelFetch(u_paths, ivec2(v_shape.xy) + px - ivec2(v_extra.xy), 0).r;
        o = pm * g;
    } else if (kind == 6) {
        // SPEC-D.3.2 in the integers the CPU has: the column is a quotient
        // that goes up by `step` a pixel from the quad's first, the row
        // likewise; from the other end when mirrored. Unsigned, as the
        // numerator passes 2^31.
        int at = int(v_shape.x);
        ivec4 across = texelFetch(u_edges, ivec2(at % EDGES_PER_ROW, at / EDGES_PER_ROW), 0);
        at += 1;
        ivec4 down = texelFetch(u_edges, ivec2(at % EDGES_PER_ROW, at / EDGES_PER_ROW), 0);
        at += 1;
        ivec4 from = texelFetch(u_edges, ivec2(at % EDGES_PER_ROW, at / EDGES_PER_ROW), 0);
        int flags = int(v_extra.x);
        int sx = across.x + int((uint(across.y) + uint(px.x - from.x) * uint(across.w)) / uint(across.z));
        int sy = down.x + int((uint(down.y) + uint(px.y - from.y) * uint(down.w)) / uint(down.z));
        if ((flags & 1) != 0) {
            sx = (across.w >> 4) - 1 - sx;
        }
        if ((flags & 2) != 0) {
            sy = (down.w >> 4) - 1 - sy;
        }
        ivec4 t = ivec4(texelFetch(u_image, from.zw + ivec2(sx, sy), 0) * 255.0 + 0.5);
        o = vec4(vec3((t.rgb * t.a + 127) / 255), float(t.a)) / 255.0;
    } else if (kind == 7) {
        // SPEC-L.35.4 in the CPU's integers.
        ivec4 t = ivec4(texelFetch(u_image, px - ivec2(v_shape.xy), 0) * 255.0 + 0.5);
        ivec4 c8 = ivec4(c * 255.0 + 0.5);
        ivec3 k = (c8.rgb * c8.a + 127) / 255;
        o = vec4(vec3((t.rgb * k + 127) / 255), float((t.a * c8.a + 127) / 255)) / 255.0;
    } else {
        o = pm * (float(fill(px, int(v_shape.x), int(v_shape.y))) / 255.0);
    }
    o_color = o * clipped(p, v_misc.y);
}
"#;

const BLIT_VERTEX: &str = r#"
uniform vec4 u_rect;
uniform vec2 u_size;
void main() {
    vec2 corner = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    vec2 q = mix(u_rect.xy, u_rect.zw, corner);
    gl_Position = vec4(q.x / u_size.x * 2.0 - 1.0, 1.0 - q.y / u_size.y * 2.0, 0.0, 1.0);
}
"#;

const BLIT_FRAGMENT: &str = r#"
uniform sampler2D u_tex;
uniform vec2 u_origin;
uniform float u_height;
uniform int u_flip;
out vec4 o_color;
void main() {
    vec2 p = vec2(gl_FragCoord.x, u_height - gl_FragCoord.y);
    ivec2 t = ivec2(floor(p - u_origin));
    if (u_flip == 1) {
        t.y = textureSize(u_tex, 0).y - 1 - t.y;
    }
    o_color = texelFetch(u_tex, t, 0);
}
"#;

/// A shelf packer over a `w` × `h` texture.
#[derive(Default)]
struct Shelves {
    w: i32,
    h: i32,
    /// (y, height, next x) of each shelf.
    shelves: Vec<(i32, i32, i32)>,
    bottom: i32,
}

impl Shelves {
    fn new(w: i32, h: i32) -> Self {
        Self {
            w,
            h,
            ..Self::default()
        }
    }

    /// Room for a `w` × `h` box, with a texel of margin.
    fn place(&mut self, w: i32, h: i32) -> Option<(i32, i32)> {
        let (bw, bh) = (w + 1, h + 1);
        if bw > self.w {
            return None;
        }
        for s in &mut self.shelves {
            if bh <= s.1 && s.2 + bw <= self.w {
                let at = (s.2, s.0);
                s.2 += bw;
                return Some(at);
            }
        }
        if self.bottom + bh > self.h {
            return None;
        }
        self.shelves.push((self.bottom, bh, bw));
        let at = (0, self.bottom);
        self.bottom += bh;
        Some(at)
    }
}

/// The glyph atlas: an R8 texture, its CPU copy, where each bitmap is.
struct Atlas {
    tex: gles::Texture,
    shadow: Vec<u8>,
    shelves: Shelves,
    at: HashMap<CacheKey, (i32, i32)>,
    dirty: Option<Pixels>,
    /// Unique across every atlas of the process and new at every clear:
    /// what a run's remembered positions are checked against.
    generation: u64,
}

/// The source of [`Atlas::generation`].
static ATLAS_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn atlas_generation() -> u64 {
    ATLAS_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Atlas {
    fn clear(&mut self) {
        self.at.clear();
        self.shelves = Shelves::new(ATLAS_SIDE, ATLAS_SIDE);
        self.dirty = None;
        self.generation = atlas_generation();
    }

    /// The atlas positions of every glyph of `run`: remembered on the run
    /// when it was drawn since the atlas last started over, otherwise
    /// looked up (and added) glyph by glyph. `Ok(None)`: the atlas is full.
    fn run(
        &mut self,
        run: &crate::raster::ResolvedRun,
        glyphs: &[SwashImage],
        keys: &[CacheKey],
        stats: &mut GlStats,
    ) -> Result<Option<crate::raster::AtlasSpots>, GlError> {
        let mut memo = run.atlas.lock().unwrap_or_else(|e| e.into_inner());
        if memo.0 == self.generation && memo.1.len() == run.glyphs.len() {
            return Ok(Some(std::sync::Arc::clone(&memo.1)));
        }
        let mut at = Vec::with_capacity(run.glyphs.len());
        for g in &run.glyphs {
            let i = g.image as usize;
            match self.glyph(keys[i], &glyphs[i], stats)? {
                Some(p) => at.push(p),
                None => return Ok(None),
            }
        }
        let at: crate::raster::AtlasSpots = at.into();
        *memo = (self.generation, std::sync::Arc::clone(&at));
        Ok(Some(at))
    }

    /// Where glyph `key` is, adding it; `Err` for a bitmap the pipeline
    /// does not draw, `Ok(None)` when the atlas is full.
    fn glyph(
        &mut self,
        key: CacheKey,
        image: &SwashImage,
        stats: &mut GlStats,
    ) -> Result<Option<(i32, i32)>, GlError> {
        if let Some(&at) = self.at.get(&key) {
            return Ok(Some(at));
        }
        let (w, h) = (image.placement.width as i32, image.placement.height as i32);
        let n = (w * h) as usize;
        let per = match image.content {
            SwashContent::Mask => 1,
            SwashContent::SubpixelMask => 3,
            SwashContent::Color => return Err(GlError::Unsupported("a colour glyph")),
        };
        if image.data.len() < n * per {
            // The reference draws nothing for it either.
            return Ok(Some(NO_BITMAP));
        }
        let Some((x, y)) = self.shelves.place(w, h) else {
            return Ok(None);
        };
        for row in 0..h {
            let dst = ((y + row) * ATLAS_SIDE + x) as usize;
            for col in 0..w {
                let i = (row * w + col) as usize;
                self.shadow[dst + col as usize] = if per == 1 {
                    image.data[i]
                } else {
                    let c = &image.data[i * 3..i * 3 + 3];
                    ((u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2])) / 3) as u8
                };
            }
        }
        let b = Pixels {
            x0: x,
            y0: y,
            x1: x + w,
            y1: y + h,
        };
        self.dirty = Some(self.dirty.map_or(b, |d| union(&d, &b)));
        self.at.insert(key, (x, y));
        stats.new_glyphs += 1;
        Ok(Some((x, y)))
    }
}

/// Where the page goes in the window, in physical pixels: its top-left
/// corner, and the rectangle (left, top, width, height) it is cut to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageAt {
    /// Left of the page's canvas.
    pub x: i64,
    /// Top of the page's canvas.
    pub y: i64,
    /// The page area: nothing of the page shows outside it (SPEC-9.6.1).
    pub clip: (i64, i64, i64, i64),
}

/// The page's framebuffer: a texture of the canvas's size.
struct Page {
    fbo: gles::Framebuffer,
    tex: gles::Texture,
    w: u32,
    h: u32,
}

/// The window's composited frame (chrome and overlays, the page area
/// transparent where the page shows), as a texture.
struct Overlay {
    tex: gles::Texture,
    w: u32,
    h: u32,
}

/// The most layers whose times are on their way back at once.
const TIMERS: usize = 4;

/// The GL pipeline, one per context (see the module docs).
pub struct GlRaster {
    program: gles::Program,
    blit: gles::Program,
    vao: gles::VertexArray,
    vbo: gles::Buffer,
    atlas: Atlas,
    paths: gles::Texture,
    clips: gles::Texture,
    edges: gles::Texture,
    /// Whether the shader fills polygons from their edges, and when it
    /// does not because its fill failed the check, why.
    fills: bool,
    fills_failed: Option<String>,
    /// What the sprite check found ([`GlRaster::verify_sprites`]): how
    /// many sprites it drew when every pixel was the reference's, or what
    /// was not. `None` until it has run. Unless it is `Some(Ok(_))`,
    /// sprites are left to the CPU: nothing is drawn by integers nobody
    /// has checked on this context.
    sprites: Option<Result<usize, String>>,
    images: HashMap<(u64, u16), (gles::Texture, u64)>,
    /// The textures of filtered pictures ([`crate::picture::Filtered::id`]),
    /// their bytes and the frame each was last drawn in.
    pictures: HashMap<u64, (gles::Texture, usize, u64)>,
    page: Option<Page>,
    overlay: Option<Overlay>,
    max_texture: i32,
    frame: u64,
    stats: GlStats,
    version: String,
    instances: Vec<u8>,
    points: Vec<(f32, f32)>,
    /// The `#version` and precision lines every program starts with.
    header: &'static str,
    /// The 3D layer's programs and buffers, made the first time a frame
    /// has a layer; `Err` when this context cannot draw it, and the CPU's
    /// reference draws it instead.
    layer3d: Option<Result<crate::gl3d::Gl3d, String>>,
    /// The page's framebuffer holds the 3D layer: the list's 2D part is
    /// drawn over it, not over white.
    over_layer: bool,
    /// The layers are timed on the card (SPEC-11.3.4): the timers on their
    /// way, each with its page, and what they have said.
    times_layers: bool,
    timers: std::collections::VecDeque<(u64, gles::Timer)>,
    layer_times: crate::layer_time::LayerTimes,
}

/// A frame built for drawing: the instances are in `GlRaster::instances`.
struct Built {
    /// The draw calls, each of one image texture.
    batches: Vec<Batch>,
    /// Every `CLIP_PUSH` of the frame, eight floats each.
    clip_table: Vec<f32>,
    /// The coverage of the paths the shader does not fill.
    paths: PathAtlas,
    /// The edges of the polygons it fills.
    edges: Vec<Edge>,
    /// How many polygons the shader fills, and how many paths have
    /// coverage in `paths`.
    fills: usize,
    coverage_paths: usize,
}

/// A polygon of the fill check: the canvas's width and height, the
/// polygon's points on it, and where in the edge table its edges go.
type CheckCase<'a> = (u32, u32, &'a [(f32, f32)], usize);

/// What [`GlRaster::check_fills`] found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FillCheck {
    /// Polygons drawn and compared.
    pub polygons: usize,
    /// Pixels compared.
    pub pixels: u64,
    /// Pixels where the framebuffer is not the reference's byte.
    pub differing: u64,
    /// The first such pixel, for the log.
    pub first: Option<String>,
    /// The largest numerator of a quotient the shader was given (the
    /// sprite check's; 0 for the fill check).
    pub largest: u64,
}

/// One instance being built.
struct Inst {
    quad: [i16; 4],
    shape: [f32; 4],
    extra: [f32; 2],
    color: u32,
    kind: i32,
    clip: i32,
}

fn push(buf: &mut Vec<u8>, i: &Inst) {
    let mut b = [0u8; INSTANCE_BYTES];
    for (k, v) in i.quad.iter().enumerate() {
        b[k * 2..k * 2 + 2].copy_from_slice(&v.to_ne_bytes());
    }
    for (k, v) in i.shape.iter().chain(&i.extra).enumerate() {
        b[8 + k * 4..12 + k * 4].copy_from_slice(&v.to_ne_bytes());
    }
    b[32..36].copy_from_slice(&i.color.to_be_bytes());
    b[36..40].copy_from_slice(&(i.kind as u32).to_ne_bytes());
    b[40..44].copy_from_slice(&(i.clip as u32).to_ne_bytes());
    buf.extend_from_slice(&b);
}

fn union(a: &Pixels, b: &Pixels) -> Pixels {
    Pixels {
        x0: a.x0.min(b.x0),
        y0: a.y0.min(b.y0),
        x1: a.x1.max(b.x1),
        y1: a.y1.max(b.y1),
    }
}

/// Whole pixels as an instance's quad. Every op's footprint lies on the
/// canvas, whose side is at most `MAX_CANVAS_SIDE_PX` = 16 384.
fn quad(p: &Pixels) -> [i16; 4] {
    [p.x0 as i16, p.y0 as i16, p.x1 as i16, p.y1 as i16]
}

/// Compile and link a program from the shared sources, with the version
/// line the context speaks.
///
/// # Safety
/// `gl` must be current on this thread.
unsafe fn program(
    gl: &dyn gles::Gl,
    header: &str,
    vertex: &str,
    fragment: &str,
) -> Result<gles::Program, GlError> {
    let p = gl.create_program().map_err(GlError::Setup)?;
    let mut shaders = Vec::new();
    for (kind, src) in [
        (gles::VERTEX_SHADER, vertex),
        (gles::FRAGMENT_SHADER, fragment),
    ] {
        let sh = gl.create_shader(kind).map_err(GlError::Setup)?;
        gl.shader_source(sh, &format!("{header}{src}"));
        gl.compile_shader(sh);
        if !gl.get_shader_compile_status(sh) {
            return Err(GlError::Setup(format!(
                "shader: {}",
                gl.get_shader_info_log(sh)
            )));
        }
        gl.attach_shader(p, sh);
        shaders.push(sh);
    }
    gl.link_program(p);
    for sh in shaders {
        gl.detach_shader(p, sh);
        gl.delete_shader(sh);
    }
    if !gl.get_program_link_status(p) {
        return Err(GlError::Setup(format!(
            "link: {}",
            gl.get_program_info_log(p)
        )));
    }
    Ok(p)
}

/// A texture with nearest filtering and edge clamping.
///
/// # Safety
/// `gl` must be current on this thread.
unsafe fn texture(gl: &dyn gles::Gl) -> Result<gles::Texture, GlError> {
    let t = gl.create_texture().map_err(GlError::Setup)?;
    gl.bind_texture(gles::TEXTURE_2D, Some(t));
    for (k, v) in [
        (gles::TEXTURE_MIN_FILTER, gles::NEAREST),
        (gles::TEXTURE_MAG_FILTER, gles::NEAREST),
        (gles::TEXTURE_WRAP_S, gles::CLAMP_TO_EDGE),
        (gles::TEXTURE_WRAP_T, gles::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameter_i32(gles::TEXTURE_2D, k, v as i32);
    }
    Ok(t)
}

/// Four integers as a row of the integer table (the edge table, whose
/// rows the fill reads as edges): what a sprite's instance names.
fn ints(a: i64, b: i64, c: i64, d: i64) -> Edge {
    Edge {
        x: a as i32,
        dx: b as i32,
        first_y: c as i32,
        last_y: d as i32,
        winding: 0,
    }
}

fn gl_error(gl: &dyn gles::Gl, what: &str) -> Result<(), GlError> {
    // SAFETY: the callers hold `gl` current.
    let e = unsafe { gl.get_error() };
    if e == gles::NO_ERROR {
        Ok(())
    } else {
        Err(GlError::Draw(format!("{what}: GL error 0x{e:04X}")))
    }
}

impl GlRaster {
    /// Build the pipeline on `gl`, which must be current on this thread
    /// and speak OpenGL 3.3 or later, or OpenGL ES 3.0 or later. With
    /// `fills` the shader fills polygons from their edges if its fill
    /// passes the check ([`GlRaster::verify_fills`]); without, nothing
    /// of the fill is drawn, the check included, and every path gets its
    /// coverage from the CPU.
    ///
    /// # Safety
    /// `gl` must be a valid context, current on the calling thread, for
    /// this and every later call with it.
    pub unsafe fn new(gl: &dyn gles::Gl, fills: bool) -> Result<Self, GlError> {
        let v = gl.version();
        let ok = if v.is_embedded {
            (v.major, v.minor) >= (3, 0)
        } else {
            (v.major, v.minor) >= (3, 3)
        };
        let version = format!(
            "{} {}.{} ({}; {})",
            if v.is_embedded { "OpenGL ES" } else { "OpenGL" },
            v.major,
            v.minor,
            gl.get_parameter_string(gles::RENDERER),
            gl.get_parameter_string(gles::VERSION)
        );
        if !ok {
            return Err(GlError::Setup(format!(
                "{version}: OpenGL 3.3 or OpenGL ES 3.0 is needed"
            )));
        }
        let header = if v.is_embedded {
            "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;\nprecision highp isampler2D;\n"
        } else {
            "#version 330 core\n"
        };
        // The shader walks as many edges, in rows as long, as the table
        // is built with.
        let with_table = format!(
            "{header}#define MAX_EDGES {}\n#define EDGES_PER_ROW {}\n",
            fill::MAX_EDGES,
            EDGES_PER_ROW
        );
        let program = program(gl, &with_table, VERTEX, FRAGMENT)?;
        let blit = program_blit(gl, header)?;
        let vao = gl.create_vertex_array().map_err(GlError::Setup)?;
        let vbo = gl.create_buffer().map_err(GlError::Setup)?;
        let atlas_tex = texture(gl)?;
        let shadow = vec![0u8; (ATLAS_SIDE * ATLAS_SIDE) as usize];
        gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
        gl.tex_image_2d(
            gles::TEXTURE_2D,
            0,
            gles::R8 as i32,
            ATLAS_SIDE,
            ATLAS_SIDE,
            0,
            gles::RED,
            gles::UNSIGNED_BYTE,
            gles::PixelUnpackData::Slice(Some(&shadow)),
        );
        let paths = texture(gl)?;
        let clips = texture(gl)?;
        let edges = texture(gl)?;
        let max_texture = gl.get_parameter_i32(gles::MAX_TEXTURE_SIZE);
        gl_error(gl, "setup")?;
        let mut made = Self {
            program,
            blit,
            vao,
            vbo,
            atlas: Atlas {
                tex: atlas_tex,
                shadow,
                shelves: Shelves::new(ATLAS_SIDE, ATLAS_SIDE),
                at: HashMap::new(),
                dirty: None,
                generation: atlas_generation(),
            },
            paths,
            clips,
            edges,
            fills: true,
            fills_failed: None,
            sprites: None,
            images: HashMap::new(),
            pictures: HashMap::new(),
            page: None,
            overlay: None,
            max_texture,
            frame: 0,
            stats: GlStats::default(),
            version,
            instances: Vec::new(),
            points: Vec::new(),
            header,
            layer3d: None,
            over_layer: false,
            times_layers: false,
            timers: std::collections::VecDeque::new(),
            layer_times: crate::layer_time::LayerTimes::default(),
        };
        if fills {
            // Whatever it finds, the pipeline is built.
            let _ = made.verify_fills(gl, 0);
        } else {
            made.fills = false;
        }
        let _ = made.verify_sprites(gl, 0);
        Ok(made)
    }

    /// Check the shader's fill ([`GlRaster::check_fills`]) and turn it
    /// on or off by what the check finds: `Err` says why it is off. The
    /// fill is integer arithmetic that must give the reference's bytes,
    /// and nothing but this context can say whether its driver does it
    /// so; a driver that fails keeps the pipeline and gets its polygons
    /// from coverage textures, as every path was before the shader
    /// filled any. Run when the pipeline is built, before any page is
    /// drawn; run later it removes the page drawn last.
    ///
    /// `skew` is added to the coverage the check expects: 0, but for a
    /// test of what a failed check leads to.
    pub fn verify_fills(&mut self, gl: &dyn gles::Gl, skew: u8) -> Result<(), &str> {
        let failed = match self.check_fills_against(gl, 0, skew) {
            Ok(c) if c.differing == 0 => None,
            Ok(c) => Some(format!(
                "{} of {} pixels differ{}",
                c.differing,
                c.pixels,
                c.first.map(|f| format!(", first {f}")).unwrap_or_default()
            )),
            Err(e) => Some(e.to_string()),
        };
        // An error the check raised is the check's, not the pipeline's.
        // A context that goes on reporting one is lost, and says so to
        // the first frame.
        for _ in 0..64 {
            // SAFETY: `gl` is current (the contract of `new`).
            if unsafe { gl.get_error() } == gles::NO_ERROR {
                break;
            }
        }
        self.fills = failed.is_none();
        self.fills_failed = failed;
        match &self.fills_failed {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    /// Check the shader's sprites ([`GlRaster::check_sprites`]) and keep
    /// what the check finds: after an `Err`, a frame that draws a sprite
    /// is [`GlError::Unsupported`] and the software path draws it. Which
    /// source pixel a sprite's pixel takes is a quotient of 32-bit
    /// unsigned integers (SPEC-D.3.2), and nothing but this context can
    /// say whether its driver divides them exactly. Run when the pipeline
    /// is built, before any page is drawn.
    ///
    /// `skew` is added to the red the check expects: 0, but for a test of
    /// what a failed check leads to.
    pub fn verify_sprites(&mut self, gl: &dyn gles::Gl, skew: u8) -> Result<(), &str> {
        let found = match self.check_sprites_against(gl, 0, skew) {
            Ok(c) if c.differing == 0 => Ok(c.polygons),
            Ok(c) => Err(format!(
                "{} of {} pixels differ{}",
                c.differing,
                c.pixels,
                c.first.map(|f| format!(", first {f}")).unwrap_or_default()
            )),
            Err(e) => Err(e.to_string()),
        };
        for _ in 0..64 {
            // SAFETY: `gl` is current (the contract of `new`).
            if unsafe { gl.get_error() } == gles::NO_ERROR {
                break;
            }
        }
        self.sprites = Some(found);
        self.sprites().map(|_| ())
    }

    /// How many sprites the check drew and found the reference's on this
    /// context, which then draws sprites with its shader; `Err` with what
    /// the check found when it did not, or that it has not run: sprites
    /// are then left to the CPU.
    pub fn sprites(&self) -> Result<usize, &str> {
        match &self.sprites {
            Some(Ok(n)) => Ok(*n),
            Some(Err(why)) => Err(why),
            None => Err("the sprite check has not run"),
        }
    }

    /// Draw sprites with the shader, one at a time on a canvas of its
    /// own, and compare every pixel with the source pixel
    /// [`raster::SpritePlace`] gives it: the sheet's pixels are opaque
    /// and each says where it is, so a pixel taken from one column or row
    /// off shows.
    ///
    /// The fixed sprites are chosen for what a driver's integers could
    /// get wrong. On a square of 64 pixels: at whole pixels and at the
    /// fractions a scale of 1.25 to 1.75 gives, where a float's quotient
    /// lands on a whole number; enlarged until a source pixel is wider
    /// than the canvas; shrunk until most source pixels are skipped; with
    /// its left edge millions of pixels off; in each mirroring. On strips
    /// as long as the largest canvas there is (16 384 pixels, where the
    /// textures allow), across and down, from sheets as large as the
    /// textures allow: the last three draw a sprite 64 million pixels
    /// long, where the numerator of the quotient passes 2^31 on the far
    /// third of the strip and a division in signed integers, or in
    /// floats, gives other pixels (granskning 0030:4). `largest` in the
    /// result is the largest numerator there was, so that a test can ask
    /// that the check went that far. Then `extra` generated ones on the
    /// same canvases.
    ///
    /// Leaves no page behind, as [`GlRaster::check_fills`].
    pub fn check_sprites(&mut self, gl: &dyn gles::Gl, extra: u32) -> Result<FillCheck, GlError> {
        self.check_sprites_against(gl, extra, 0)
    }

    fn check_sprites_against(
        &mut self,
        gl: &dyn gles::Gl,
        extra: u32,
        skew: u8,
    ) -> Result<FillCheck, GlError> {
        let side = CHECK_SIDE;
        let long = raster::MAX_CANVAS_SIDE_PX.min(self.max_texture.max(2) as u32);
        let l = long as f32;
        let wide = (self.max_texture.clamp(2, 8192)) as u32;
        // Pixel (x, y) is (x, x >> 8 | y << 5, y, 255): opaque, and no two
        // alike within a sheet.
        let sheet = |w: u32, h: u32| {
            let mut img = RgbaImage::new(w, h);
            for (i, px) in img.data.chunks_exact_mut(4).enumerate() {
                let (x, y) = (i as u32 % w, i as u32 / w);
                px.copy_from_slice(&[x as u8, ((x >> 8) | (y << 5)) as u8, y as u8, 255]);
            }
            img
        };
        let sheets = [sheet(37, 5), sheet(wide, 3), sheet(3, wide)];
        let mut textures = Vec::new();
        for img in &sheets {
            // SAFETY: `gl` is current (the contract of `new`); the data is
            // width × height × 4 bytes (`RgbaImage`).
            textures.push(unsafe {
                let t = texture(gl)?;
                gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
                gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
                gl.tex_image_2d(
                    gles::TEXTURE_2D,
                    0,
                    gles::RGBA8 as i32,
                    img.width as i32,
                    img.height as i32,
                    0,
                    gles::RGBA,
                    gles::UNSIGNED_BYTE,
                    gles::PixelUnpackData::Slice(Some(&img.data)),
                );
                t
            });
        }
        let mut found = FillCheck::default();
        // Draw one sprite and compare; `false` when no pixel of it is on
        // the canvas.
        let mut run = |this: &mut Self,
                       (w, h): (u32, u32),
                       which: usize,
                       dest: [f32; 4],
                       scale: f32,
                       src: [u16; 4],
                       flags: u8,
                       first: usize|
         -> Result<bool, GlError> {
            let img = &sheets[which];
            let source = raster::Source::part(img, src, flags).ok_or_else(|| {
                GlError::Draw(format!("sprite check: {src:?} is not on its sheet"))
            })?;
            let [x, y, dw, dh] = dest;
            let Some(p) = raster::SpritePlace::new(x, y, dw, dh, scale, w, h) else {
                return Ok(false);
            };
            let q = p.pixels();
            let (across, down) = (p.walk_x(q.x0, source.w), p.walk_y(q.y0, source.h));
            for (walk, pixels) in [(across, q.x1 - q.x0), (down, q.y1 - q.y0)] {
                let numerator = walk.rest + i64::from(pixels - 1) * walk.step;
                found.largest = found.largest.max(numerator as u64);
            }
            if across.span >= SPRITE_MAX_SPAN || down.span >= SPRITE_MAX_SPAN {
                return Err(GlError::Draw(format!(
                    "sprite check: {dest:?} x{scale} is beyond the shader's integers"
                )));
            }
            let mut edges = vec![ints(0, 0, 1, 0); first];
            edges.push(ints(across.first, across.rest, across.span, across.step));
            edges.push(ints(down.first, down.rest, down.span, down.step));
            edges.push(ints(
                i64::from(q.x0),
                i64::from(q.y0),
                i64::from(source.x0),
                i64::from(source.y0),
            ));
            this.instances.clear();
            push(
                &mut this.instances,
                &Inst {
                    quad: quad(&q),
                    shape: [first as f32, 0.0, 0.0, 0.0],
                    extra: [f32::from(flags), 0.0],
                    color: 0,
                    kind: KIND_SPRITE,
                    clip: 0,
                },
            );
            let built = Built {
                batches: vec![(0, 1, Some(textures[which]))],
                clip_table: vec![0.0; 8],
                paths: PathAtlas::new(1, 1),
                edges,
                fills: 0,
                coverage_paths: 0,
            };
            // SAFETY: `gl` is current (the contract of `new`).
            unsafe { this.draw_built(gl, w, h, &built)? };
            gl_error(gl, "sprite check")?;
            let Some(page) = this.read_page(gl) else {
                return Err(GlError::Draw("sprite check: no page".into()));
            };
            found.polygons += 1;
            for py in 0..h {
                for px in 0..w {
                    let at = ((py * w + px) * 4) as usize;
                    let inside =
                        (q.x0..q.x1).contains(&(px as i32)) && (q.y0..q.y1).contains(&(py as i32));
                    let want = if inside {
                        let (mut i, mut j) = (
                            p.column(px as i32, source.w) as u32,
                            p.row(py as i32, source.h) as u32,
                        );
                        if source.mirror_x {
                            i = source.w - 1 - i;
                        }
                        if source.mirror_y {
                            j = source.h - 1 - j;
                        }
                        let mut t = img
                            .pixel(source.x0 + i, source.y0 + j)
                            .unwrap_or([0, 0, 0, 0]);
                        t[0] = t[0].wrapping_add(skew);
                        t
                    } else {
                        [255; 4]
                    };
                    found.pixels += 1;
                    if page.data[at..at + 4] != want {
                        found.differing += 1;
                        if found.first.is_none() {
                            found.first = Some(format!(
                                "({px}, {py}) of {src:?} over {dest:?} x{scale} on {w}x{h}: {:?}, not {want:?}",
                                &page.data[at..at + 4]
                            ));
                        }
                    }
                }
            }
            Ok(true)
        };
        let all = [0, 0, 37, 5];
        let across = [0, 0, wide as u16, 3];
        let down = [0, 0, 3, wide as u16];
        // (canvas, sheet, destination, scale, source, flags, table row)
        type Case = ((u32, u32), usize, [f32; 4], f32, [u16; 4], u8, usize);
        let fixed: [Case; 23] = [
            ((side, side), 0, [3.0, 4.0, 37.0, 5.0], 1.0, all, 0, 0),
            ((side, side), 0, [2.0, 3.0, 37.0, 5.0], 1.5, all, 0, 0),
            ((side, side), 0, [1.0, 1.0, 37.0, 5.0], 1.25, all, 1, 0),
            (
                (side, side),
                0,
                [0.0, 2.0, 37.0, 5.0],
                1.75,
                all,
                2,
                EDGES_PER_ROW - 1,
            ),
            ((side, side), 0, [0.5, 0.25, 30.0, 40.0], 1.5, all, 3, 0),
            (
                (side, side),
                0,
                [-3.3, -2.7, 71.1, 68.9],
                1.0,
                [5, 1, 30, 3],
                0,
                0,
            ),
            (
                (side, side),
                0,
                [10.2, 20.6, 9.7, 3.1],
                2.0,
                [1, 1, 35, 4],
                1,
                0,
            ),
            ((side, side), 0, [0.0, 0.0, 5.0, 2.0], 1.0, all, 0, 0),
            (
                (side, side),
                0,
                [-900.0, -700.0, 2100.0, 1650.0],
                1.0,
                all,
                3,
                0,
            ),
            (
                (side, side),
                0,
                [-3_000_000.3, -2.0, 6_000_000.9, 70.0],
                1.0,
                all,
                0,
                0,
            ),
            (
                (side, side),
                0,
                [-1.0, -5_000_000.6, 70.0, 10_000_001.3],
                3.0,
                all,
                2,
                0,
            ),
            (
                (side, side),
                0,
                [-16_000_000.0, 0.0, 16_777_216.0, 64.0],
                3.0,
                all,
                1,
                0,
            ),
            (
                (side, side),
                1,
                [0.0, 0.0, 64.0, 64.0],
                1.0,
                across,
                0,
                3 * EDGES_PER_ROW - 2,
            ),
            (
                (side, side),
                1,
                [-8000.5, 1.0, 8192.0, 3.0],
                1.0,
                across,
                0,
                0,
            ),
            ((long, 2), 1, [0.0, 0.0, l, 2.0], 1.0, across, 0, 0),
            ((long, 2), 1, [0.3, 0.0, l - 0.7, 2.0], 1.0, across, 1, 0),
            ((long, 2), 1, [-0.4, 0.0, l * 0.75, 3.0], 1.5, across, 0, 0),
            (
                (long, 2),
                1,
                [-9_000_000.0, 0.0, 9_100_000.0, 2.0],
                1.0,
                across,
                0,
                0,
            ),
            (
                (long, 2),
                1,
                [-3.0, -1.0, 16_000_000.0, 3.0],
                4.0,
                across,
                1,
                0,
            ),
            ((2, long), 0, [0.0, 0.2, 2.0, l - 0.9], 1.0, all, 2, 0),
            // 64 million pixels long, from 240 000 pixels left of the
            // strip: the quotient's rest starts at 0.72 of the span and
            // the numerator passes 2^31 from pixel 10 760 on.
            (
                (long, 2),
                1,
                [-60_000.0, 0.0, 16_000_000.0, 2.0],
                4.0,
                across,
                0,
                0,
            ),
            (
                (long, 2),
                1,
                [-60_000.0, 0.0, 16_000_000.0, 2.0],
                1.0,
                across,
                1,
                0,
            ),
            (
                (2, long),
                2,
                [0.0, -60_000.0, 2.0, 16_000_000.0],
                4.0,
                down,
                2,
                0,
            ),
        ];
        let mut result = Ok(());
        for (canvas, which, dest, scale, src, flags, first) in fixed {
            result = result.and_then(|()| {
                match run(self, canvas, which, dest, scale, src, flags, first)? {
                    true => Ok(()),
                    false => Err(GlError::Draw(format!(
                        "sprite check: {dest:?} x{scale} is not on its canvas"
                    ))),
                }
            });
        }
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut unit = move || {
            seed ^= seed >> 12;
            seed ^= seed << 25;
            seed ^= seed >> 27;
            (seed.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
        };
        for i in 0..extra {
            let canvas = [(side, side), (side, side), (long, 3), (3, long)][(i % 4) as usize];
            let which = (i % 3) as usize;
            let (iw, ih) = (sheets[which].width, sheets[which].height);
            let sx = (unit() * iw as f32) as u32;
            let sy = (unit() * ih as f32) as u32;
            let sw = 1 + (unit() * (iw - sx) as f32) as u32;
            let sh = 1 + (unit() * (ih - sy) as f32) as u32;
            let src = [sx, sy, sw.min(iw - sx), sh.min(ih - sy)].map(|v| v as u16);
            let scale = [1.0, 1.25, 1.5, 1.75, 2.0, 0.9, 3.0, 1.1][(unit() * 8.0) as usize % 8];
            let reach = if i % 3 == 0 { 3000.0 } else { 30.0 };
            let (cw, ch) = (canvas.0 as f32 / scale, canvas.1 as f32 / scale);
            let x = -reach * unit() + unit() * cw * 0.5;
            let y = -reach * unit() + unit() * ch * 0.5;
            let dw = 0.5 + unit() * (cw + 2.0 * reach);
            let dh = 0.5 + unit() * (ch + 2.0 * reach);
            let flags = (unit() * 4.0) as u8 % 4;
            result = result.and_then(|()| {
                run(self, canvas, which, [x, y, dw, dh], scale, src, flags, 0).map(|_| ())
            });
        }
        self.instances.clear();
        self.stats = GlStats::default();
        // SAFETY: `gl` is current (the contract of `new`); the textures and
        // the page are this check's own.
        unsafe {
            for t in textures {
                gl.delete_texture(t);
            }
            if let Some(p) = self.page.take() {
                gl.delete_framebuffer(p.fbo);
                gl.delete_texture(p.tex);
            }
        }
        result.map(|()| found)
    }

    /// Whether the shader fills polygons from their edges: `Err` with
    /// what the check at start found when it does not because its fill
    /// is not the reference's on this context, `Ok(false)` when it was
    /// turned off ([`GlRaster::set_fills`]).
    pub fn fills(&self) -> Result<bool, &str> {
        match &self.fills_failed {
            Some(why) => Err(why),
            None => Ok(self.fills),
        }
    }

    /// Fill polygons in the shader, or draw every path from coverage
    /// rasterized on the CPU (what the equivalence tests compare the
    /// shader's fill with). A context whose fill failed the check stays
    /// off.
    pub fn set_fills(&mut self, on: bool) {
        self.fills = on && self.fills_failed.is_none();
    }

    /// Draw polygons with the shader's fill, one at a time on a canvas
    /// of its own, and compare every pixel with the reference's coverage
    /// as [`crate::fill`] computes it: black on the white page, so a
    /// pixel is 255 less its coverage.
    ///
    /// The fixed polygons are chosen for what a driver could get wrong
    /// (granskning 0026:1). On a square of 64 pixels: inside the canvas,
    /// across its edges, far larger than it, thinner than a pixel, on
    /// eighths of a pixel (where an x rounded the wrong way shows), and
    /// one of sixteen edges, as many as the shader walks. On strips as
    /// long as the largest canvas the fill takes, one across and one
    /// down: an x and a sub-row with every bit they can have. Two of
    /// them name edges on later rows of the table, one across the end
    /// of a row. Every one must be the shader's to draw. Then `extra`
    /// generated ones, on the same canvases.
    ///
    /// Leaves no page behind: run after a page was drawn, the window
    /// shows none until the next is.
    pub fn check_fills(&mut self, gl: &dyn gles::Gl, extra: u32) -> Result<FillCheck, GlError> {
        self.check_fills_against(gl, extra, 0)
    }

    /// [`GlRaster::check_fills`] with `skew` added to the coverage the
    /// check expects.
    fn check_fills_against(
        &mut self,
        gl: &dyn gles::Gl,
        extra: u32,
        skew: u8,
    ) -> Result<FillCheck, GlError> {
        let side = CHECK_SIDE;
        let long = fill::MAX_SIDE.min(self.max_texture.max(2) as u32);
        let l = long as f32;
        let sixteen: Vec<(f32, f32)> = (0..fill::MAX_EDGES)
            .map(|i| {
                let a = (i as f32 + 0.3) / fill::MAX_EDGES as f32 * std::f32::consts::TAU;
                (32.0 + 28.0 * a.cos(), 32.0 + 30.0 * a.sin())
            })
            .collect();
        let fixed: [CheckCase; 11] = [
            (side, side, &[(3.3, 2.1), (57.9, 11.4), (20.6, 60.2)], 0),
            (
                side,
                side,
                &[(10.25, 8.5), (50.75, 8.5), (50.75, 40.125), (10.25, 40.125)],
                0,
            ),
            (
                side,
                side,
                &[
                    (10.125, 8.375),
                    (50.625, 8.375),
                    (50.625, 40.125),
                    (10.125, 40.125),
                ],
                EDGES_PER_ROW + 7,
            ),
            (
                side,
                side,
                &[(5.0, 5.0), (60.0, 58.0), (60.4, 58.3), (5.4, 5.3)],
                0,
            ),
            (
                side,
                side,
                &[(-20.0, -9.5), (40.5, 12.0), (30.0, 80.0), (-8.0, 50.0)],
                0,
            ),
            (
                side,
                side,
                &[
                    (-900.0, -700.0),
                    (1200.0, -650.0),
                    (1000.0, 900.0),
                    (-800.0, 950.0),
                ],
                0,
            ),
            (
                side,
                side,
                &[
                    (32.0, 1.5),
                    (58.0, 16.0),
                    (58.0, 48.0),
                    (32.0, 62.5),
                    (6.0, 48.0),
                    (6.0, 16.0),
                ],
                0,
            ),
            (side, side, &sixteen, 3 * EDGES_PER_ROW - 5),
            (
                long,
                2,
                &[(l - 30.3, 0.2), (l - 0.7, 0.4), (l - 12.1, 1.9)],
                0,
            ),
            (long, 2, &[(0.3, 0.1), (l - 0.4, 0.7), (l * 0.5, 1.9)], 0),
            (
                2,
                long,
                &[(0.2, l - 30.3), (1.9, l - 12.1), (0.4, l - 0.7)],
                0,
            ),
        ];
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut unit = move || {
            seed ^= seed >> 12;
            seed ^= seed << 25;
            seed ^= seed >> 27;
            (seed.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
        };
        let mut found = FillCheck::default();
        let on = std::mem::replace(&mut self.fills, true);
        // Draw one polygon and compare; `false` when it is not the
        // shader's to draw.
        let mut run = |this: &mut Self,
                       (w, h): (u32, u32),
                       points: &[(f32, f32)],
                       first: usize|
         -> Result<bool, GlError> {
            // The edges before the polygon's own are none of its.
            let none = Edge {
                x: 0,
                dx: 0,
                first_y: 0,
                last_y: 0,
                winding: 1,
            };
            let mut edges = vec![none; first];
            let Some(n) = fill::polygon_edges(points, (w, h), &mut edges).filter(|n| *n > 0) else {
                return Ok(false);
            };
            this.instances.clear();
            push(
                &mut this.instances,
                &Inst {
                    quad: [0, 0, w as i16, h as i16],
                    shape: [first as f32, n as f32, 0.0, 0.0],
                    extra: [0.0; 2],
                    color: 0x0000_00FF,
                    kind: KIND_FILL,
                    clip: 0,
                },
            );
            let built = Built {
                batches: vec![(0, 1, None)],
                clip_table: vec![0.0; 8],
                paths: PathAtlas::new(1, 1),
                edges,
                fills: 1,
                coverage_paths: 0,
            };
            // SAFETY: `gl` is current (the contract of `new`).
            unsafe { this.draw_built(gl, w, h, &built)? };
            gl_error(gl, "fill check")?;
            let Some(img) = this.read_page(gl) else {
                return Err(GlError::Draw("fill check: no page".into()));
            };
            found.polygons += 1;
            for y in 0..h {
                for x in 0..w {
                    let at = ((y * w + x) * 4) as usize;
                    let cover = fill::coverage(&built.edges[first..], x as i32, y as i32);
                    let want = 255 - cover.saturating_add(skew);
                    found.pixels += 1;
                    if img.data[at..at + 4] != [want, want, want, 255] {
                        found.differing += 1;
                        if found.first.is_none() {
                            found.first = Some(format!(
                                "({x}, {y}) of {points:?} on {w}x{h}: {:?}, not {want}",
                                &img.data[at..at + 4]
                            ));
                        }
                    }
                }
            }
            Ok(true)
        };
        let mut result = Ok(());
        for (w, h, points, first) in fixed {
            result = result.and_then(|()| match run(self, (w, h), points, first)? {
                true => Ok(()),
                false => Err(GlError::Draw(format!(
                    "fill check: {points:?} on {w}x{h} is not the shader's to draw"
                ))),
            });
        }
        let mut points: Vec<(f32, f32)> = Vec::new();
        for i in 0..extra {
            // Convex: points on an ellipse in order of angle. Half on
            // the square, the ellipse anywhere on or about it; a
            // quarter on each strip, anywhere along it and out past
            // its far end.
            let (w, h) = [(side, side), (side, side), (long, 3), (3, long)][(i % 4) as usize];
            let n = 3 + (unit() * 3.0) as usize;
            let reach = if i % 8 < 4 { 0.0 } else { 40.0 };
            let along = |unit: &mut dyn FnMut() -> f32, len: u32| {
                -reach + unit() * (len as f32 + 2.0 * reach)
            };
            let radius = |unit: &mut dyn FnMut() -> f32, len: u32| {
                0.3 + unit() * if len == long { 300.0 } else { 70.0 }
            };
            let (rx, ry) = (radius(&mut unit, w), radius(&mut unit, h));
            let (cx, cy) = (along(&mut unit, w), along(&mut unit, h));
            let mut angles: Vec<f32> = (0..n).map(|_| unit() * std::f32::consts::TAU).collect();
            angles.sort_by(f32::total_cmp);
            points.clear();
            points.extend(
                angles
                    .iter()
                    .map(|a| (cx + rx * a.cos(), cy + ry * a.sin())),
            );
            if i % 3 == 0 {
                for p in &mut points {
                    *p = ((p.0 * 8.0).round() / 8.0, (p.1 * 8.0).round() / 8.0);
                }
            }
            // One in five names edges further into the table.
            let first = if i % 5 == 0 {
                (i as usize * 37) % (3 * EDGES_PER_ROW)
            } else {
                0
            };
            result = result.and_then(|()| run(self, (w, h), &points, first).map(|_| ()));
        }
        self.fills = on;
        self.instances.clear();
        self.stats = GlStats::default();
        if let Some(p) = self.page.take() {
            // SAFETY: as above; the page is this check's own.
            unsafe {
                gl.delete_framebuffer(p.fbo);
                gl.delete_texture(p.tex);
            }
        }
        result.map(|()| found)
    }

    /// The context's API, version and renderer, for the log.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// What the last page drawn here took.
    pub fn stats(&self) -> GlStats {
        self.stats
    }

    /// Draw a resolved frame into the page framebuffer.
    /// Draws the first `meshes` meshes of `layer` (SPEC-D.7.7) into the
    /// page's framebuffer, `w` x `h` physical pixels at `scale`, and has
    /// the next [`GlRaster::draw_page`] draw over it.
    /// `Unsupported` when this context cannot draw the layer: the caller
    /// draws the frame on the CPU.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_layer(
        &mut self,
        gl: &dyn gles::Gl,
        layer: &crate::scene3d::Layer,
        meshes: usize,
        w: u32,
        h: u32,
        scale: f32,
        images: &ImageCache,
    ) -> Result<(), GlError> {
        if w as i32 > self.max_texture || h as i32 > self.max_texture {
            return Err(GlError::Unsupported("a canvas larger than the textures"));
        }
        if self.layer3d.is_none() {
            // SAFETY: `gl` is current (the contract of `new`).
            self.layer3d =
                Some(unsafe { crate::gl3d::Gl3d::new(gl, self.header) }.map_err(|e| e.to_string()));
        }
        // SAFETY: as above.
        unsafe { self.ensure_page(gl, w, h)? };
        let page = self.page.as_ref().expect("made above").fbo;
        let Some(Ok(l3)) = self.layer3d.as_mut() else {
            return Err(GlError::Unsupported("the 3D layer on this context"));
        };
        // At most a few at a time: a card that has not answered for those is
        // asked for no more.
        let timer = if self.times_layers && self.timers.len() < TIMERS {
            // SAFETY: as above.
            unsafe { gl.begin_timer() }
        } else {
            None
        };
        // SAFETY: as above; `page` is a framebuffer of `w` x `h`.
        let drawn = unsafe { l3.draw(gl, page, w, h, scale, layer, meshes, images) };
        if let Some(t) = timer {
            // SAFETY: as above; begun above.
            unsafe { gl.end_timer() };
            self.timers.push_back((images.id(), t));
        }
        match drawn {
            Ok(()) => {}
            Err(GlError::Setup(why)) => {
                // This context cannot: the CPU draws the layer from now on.
                self.layer3d = Some(Err(why));
                return Err(GlError::Unsupported("the 3D layer on this context"));
            }
            Err(e) => return Err(e),
        }
        gl_error(gl, "3D layer")?;
        self.over_layer = true;
        Ok(())
    }

    /// The page's framebuffer holds the layer and nothing is drawn over it:
    /// a page frame for the layer's buffers too ([`Gl3d::page_drawn`]).
    ///
    /// [`Gl3d::page_drawn`]: crate::gl3d::Gl3d::page_drawn
    pub(crate) fn end_layer(&mut self, gl: &dyn gles::Gl) {
        let layer = std::mem::replace(&mut self.over_layer, false);
        if let Some(Ok(l3)) = self.layer3d.as_mut() {
            // SAFETY: `gl` is current (the contract of `new`).
            unsafe { l3.page_drawn(gl, layer) };
        }
    }

    /// How many models and images of the 3D layer have buffers on this
    /// context, and whether its multisampled frame is held.
    pub fn layer3d_held(&self) -> Option<(usize, usize, bool)> {
        match &self.layer3d {
            Some(Ok(l3)) => Some(l3.held()),
            _ => None,
        }
    }

    /// Time the layers on the card, and leave out those of a page that
    /// takes too long ([`crate::layer_time`]). The window asks for it on a
    /// graphics card; a context drawn by the processor is slow for reasons
    /// that are not the page's.
    pub fn time_layers(&mut self, on: bool) {
        self.times_layers = on;
    }

    /// What the card took for a layer of `page` ([`ImageCache::id`]).
    pub fn layer_took(&mut self, page: u64, took: std::time::Duration) {
        self.layer_times.took(page, took);
    }

    /// Whether the layers of `page` take too long on this card. Reads the
    /// timers that have come back; waits for none.
    pub(crate) fn layer_too_slow(&mut self, gl: &dyn gles::Gl, page: u64) -> bool {
        while let Some(&(of, t)) = self.timers.front() {
            // SAFETY: `gl` is current (the contract of `new`), and the timer
            // one of its own that was ended.
            let Some(ns) = (unsafe { gl.timer(t) }) else {
                break;
            };
            self.timers.pop_front();
            self.layer_took(of, std::time::Duration::from_nanos(ns));
        }
        self.layer_times.left_out(page)
    }

    /// Why the 3D layer is not drawn on this context, once it was tried.
    pub fn layer3d_failed(&self) -> Option<&str> {
        match &self.layer3d {
            Some(Err(why)) => Some(why),
            _ => None,
        }
    }

    pub(crate) fn draw_page(
        &mut self,
        gl: &dyn gles::Gl,
        f: &Resolved,
        glyphs: &[SwashImage],
        keys: &[CacheKey],
        images: &ImageCache,
    ) -> Result<(), GlError> {
        // Taken here, so that a frame that fails before it is drawn leaves
        // the next one drawn over white.
        let over_layer = std::mem::replace(&mut self.over_layer, false);
        if let Some(Ok(l3)) = self.layer3d.as_mut() {
            // SAFETY: `gl` is current (the contract of `new`).
            unsafe { l3.page_drawn(gl, over_layer) };
        }
        let (w, h) = (f.size.width(), f.size.height());
        if w as i32 > self.max_texture || h as i32 > self.max_texture {
            return Err(GlError::Unsupported("a canvas larger than the textures"));
        }
        self.frame += 1;
        self.stats = GlStats::default();
        let started = Stopwatch::start();
        let mut built = self.build(gl, f, glyphs, keys, images)?;
        if built.is_none() {
            // The atlas filled up: start it over and try once more.
            self.atlas.clear();
            built = self.build(gl, f, glyphs, keys, images)?;
        }
        let Some(built) = built else {
            return Err(GlError::Unsupported("more glyphs than the atlas holds"));
        };
        self.stats.build = started.elapsed();
        self.stats.fills = built.fills;
        self.stats.coverage_paths = built.coverage_paths;
        self.over_layer = over_layer;
        // SAFETY: `gl` is current (the contract of `new`).
        let drawn = unsafe { self.draw_built(gl, w, h, &built) };
        self.over_layer = false;
        drawn?;
        self.stats.prepare = started.elapsed();
        gl_error(gl, "page")?;
        // Images not drawn for a while go, and those the page's own cache
        // has let go (SPEC-9.3.11).
        let frame = self.frame;
        let stale: Vec<_> = self
            .images
            .iter()
            .filter(|((cache, id), (_, used))| {
                frame - used > IMAGE_TTL_FRAMES || *cache == images.id() && images.get(*id).is_err()
            })
            .map(|(k, (t, _))| (*k, *t))
            .collect();
        for (k, t) in stale {
            // SAFETY: as above.
            unsafe { gl.delete_texture(t) };
            self.images.remove(&k);
        }
        self.let_pictures_go(gl);
        Ok(())
    }

    /// Delete the textures of pictures this frame did not draw, those
    /// drawn longest ago first, until what stays is within its bounds.
    fn let_pictures_go(&mut self, gl: &dyn gles::Gl) {
        let mut bytes: usize = self.pictures.values().map(|p| p.1).sum();
        let mut count = self.pictures.len();
        let over =
            |bytes, count| bytes > PICTURE_TEXTURE_BYTES || count > crate::picture::MAX_PICTURES;
        let frame = self.frame;
        let mut unused: Vec<(u64, u64)> = self
            .pictures
            .iter()
            .filter(|(_, p)| p.2 != frame)
            .map(|(id, p)| (p.2, *id))
            .collect();
        unused.sort_unstable();
        for (used, id) in unused {
            if frame - used <= IMAGE_TTL_FRAMES && !over(bytes, count) {
                break;
            }
            if let Some((t, size, _)) = self.pictures.remove(&id) {
                // SAFETY: `gl` is current (the contract of `new`).
                unsafe { gl.delete_texture(t) };
                bytes -= size;
                count -= 1;
            }
        }
    }

    /// Draw what was built (the instances in `self.instances`) into the
    /// page framebuffer at `w` × `h`, on white.
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    unsafe fn draw_built(
        &mut self,
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
        built: &Built,
    ) -> Result<(), GlError> {
        // Every slice handed over is as long as the size given with it.
        self.ensure_page(gl, w, h)?;
        self.upload_atlas(gl);
        self.upload_clips(gl, &built.clip_table);
        self.upload_paths(gl, &built.paths);
        self.upload_edges(gl, &built.edges);
        let page = self.page.as_ref().expect("made above");
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(page.fbo));
        gl.viewport(0, 0, w as i32, h as i32);
        gl.disable(gles::SCISSOR_TEST);
        gl.disable(gles::DEPTH_TEST);
        if !self.over_layer {
            gl.clear_color(1.0, 1.0, 1.0, 1.0);
            gl.clear(gles::COLOR_BUFFER_BIT);
        }
        gl.enable(gles::BLEND);
        gl.blend_func(gles::ONE, gles::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(self.program));
        let loc = |n: &str| gl.get_uniform_location(self.program, n);
        gl.uniform_2_f32(loc("u_size").as_ref(), w as f32, h as f32);
        gl.uniform_1_f32(loc("u_height").as_ref(), h as f32);
        for (unit, name, tex) in [
            (0, "u_atlas", self.atlas.tex),
            (1, "u_paths", self.paths),
            (2, "u_clips", self.clips),
            (4, "u_edges", self.edges),
        ] {
            gl.active_texture(gles::TEXTURE0 + unit);
            gl.bind_texture(gles::TEXTURE_2D, Some(tex));
            gl.uniform_1_i32(loc(name).as_ref(), unit as i32);
        }
        gl.uniform_1_i32(loc("u_image").as_ref(), 3);
        gl.bind_vertex_array(Some(self.vao));
        gl.bind_buffer(gles::ARRAY_BUFFER, Some(self.vbo));
        gl.buffer_data_u8_slice(gles::ARRAY_BUFFER, &self.instances, gles::STREAM_DRAW);
        self.stats.upload_bytes += self.instances.len();
        self.stats.instances = self.instances.len() / INSTANCE_BYTES;
        for &(start, count, image) in &built.batches {
            gl.active_texture(gles::TEXTURE3);
            gl.bind_texture(gles::TEXTURE_2D, image);
            let base = (start * INSTANCE_BYTES) as i32;
            let stride = INSTANCE_BYTES as i32;
            for loc in 0..5 {
                gl.enable_vertex_attrib_array(loc);
                gl.vertex_attrib_divisor(loc, 1);
            }
            gl.vertex_attrib_pointer_i32(0, 4, gles::SHORT, stride, base);
            gl.vertex_attrib_pointer_f32(1, 4, gles::FLOAT, false, stride, base + 8);
            gl.vertex_attrib_pointer_f32(2, 2, gles::FLOAT, false, stride, base + 24);
            gl.vertex_attrib_pointer_f32(3, 4, gles::UNSIGNED_BYTE, true, stride, base + 32);
            gl.vertex_attrib_pointer_i32(4, 2, gles::UNSIGNED_INT, stride, base + 36);
            gl.draw_arrays_instanced(gles::TRIANGLE_STRIP, 0, 4, count as i32);
            self.stats.draws += 1;
        }
        gl.bind_vertex_array(None);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        Ok(())
    }

    /// The instances of a frame, in batches of one image texture each,
    /// with the clip table, the edges of the polygons the shader fills
    /// and the coverage of the other paths; `None` when the atlas is
    /// full.
    fn build(
        &mut self,
        gl: &dyn gles::Gl,
        f: &Resolved,
        glyphs: &[SwashImage],
        keys: &[CacheKey],
        images: &ImageCache,
    ) -> Result<Option<Built>, GlError> {
        let s = f.scale;
        let (cw, ch) = (f.size.width(), f.size.height());
        self.instances.clear();
        let mut batches: Vec<Batch> = Vec::new();
        let mut clip_table = vec![0.0f32; 8];
        let mut stack: Vec<i32> = Vec::new();
        // Room for a path as wide as the canvas (its footprint is never
        // wider) with its texel of margin, and at least what the coverage
        // has always been packed into; never more than a texture can be.
        // And rows for [`PATHS_CANVASES`] canvases of coverage: more than
        // that in one frame is the CPU path's, so what a page can make
        // this process rasterize, hold and upload a frame is bounded by
        // its window and not by the card's largest texture.
        let side = (cw as i32 + 1).max(PATHS_SIDE).min(self.max_texture);
        let rows = (ch as i32)
            .saturating_mul(PATHS_CANVASES)
            .min(self.max_texture);
        let mut paths = PathAtlas::new(side, rows);
        // The edge table is a texture too, and an instance names its
        // first edge in a float.
        let mut edges: Vec<Edge> = Vec::new();
        let most_edges = (EDGES_PER_ROW * self.max_texture.max(1) as usize).min(1 << 24);
        let (mut fills, mut coverage_paths) = (0, 0);
        let fill_room = u64::from(cw) * u64::from(ch) * FILL_EDGES_PER_PIXEL;
        let mut fill_work = 0u64;
        let mut current: Option<gles::Texture> = None;
        let mut start = 0usize;
        let mut count = 0usize;
        for (i, op) in f.ops[..f.report.ops_done].iter().enumerate() {
            let clip = stack.last().copied().unwrap_or(0);
            match op {
                Op::ClipPush { x, y, w, h, radius } => {
                    let parent = clip as f32;
                    let mut e = [0.0f32; 8];
                    e[5] = parent;
                    let rect = raster::sane(&[*x, *y, *w, *h, *radius])
                        .then(|| {
                            tiny_skia::Rect::from_xywh(
                                x * s,
                                y * s,
                                (w * s).max(0.0),
                                (h * s).max(0.0),
                            )
                        })
                        .flatten();
                    match rect {
                        Some(r) if radius * s > 0.0 => {
                            let rad = (radius * s).min(r.width() / 2.0).min(r.height() / 2.0);
                            e[..4].copy_from_slice(&[r.left(), r.top(), r.right(), r.bottom()]);
                            e[4] = rad;
                            e[6] = 1.0;
                        }
                        Some(r) => match raster::exact_pixels(&r, cw, ch) {
                            Some(p) => e[..4].copy_from_slice(&[
                                p.x0 as f32,
                                p.y0 as f32,
                                p.x1 as f32,
                                p.y1 as f32,
                            ]),
                            None => e[6] = 2.0,
                        },
                        None => e[6] = 2.0,
                    }
                    clip_table.extend_from_slice(&e);
                    stack.push((clip_table.len() / 8 - 1) as i32);
                }
                Op::ClipPop => {
                    stack.pop();
                }
                _ => {
                    let Some(fp) = f.footprints[i] else {
                        continue;
                    };
                    let mut image_tex = None;
                    let before = self.instances.len();
                    match op {
                        Op::Rect {
                            x,
                            y,
                            w,
                            h,
                            radius,
                            color,
                        } => {
                            let r = [x * s, y * s, (x + w) * s, (y + h) * s];
                            let rad = (radius * s).max(0.0).min((w * s) / 2.0).min((h * s) / 2.0);
                            let rounded = *radius > 0.0 && rad > 0.0;
                            push(
                                &mut self.instances,
                                &Inst {
                                    quad: quad(&fp),
                                    shape: r,
                                    extra: [rad, 0.0],
                                    color: *color,
                                    kind: if rounded { KIND_RRECT } else { KIND_RECT },
                                    clip,
                                },
                            );
                        }
                        Op::Image {
                            x,
                            y,
                            w,
                            h,
                            resource_id,
                            fit,
                        } => match images.get(*resource_id) {
                            Err(_) => push(
                                &mut self.instances,
                                &Inst {
                                    quad: quad(&fp),
                                    shape: [x * s, y * s, (x + w) * s, (y + h) * s],
                                    extra: [0.0; 2],
                                    color: raster::IMAGE_PLACEHOLDER_COLOR,
                                    kind: KIND_RECT,
                                    clip,
                                },
                            ),
                            Ok(img) => {
                                let Some(p) = raster::place(
                                    *fit,
                                    img.width,
                                    img.height,
                                    x * s,
                                    y * s,
                                    w * s,
                                    h * s,
                                    cw,
                                    ch,
                                ) else {
                                    continue;
                                };
                                let all = Pixels {
                                    x0: p.px0,
                                    y0: p.py0,
                                    x1: p.px1,
                                    y1: p.py1,
                                };
                                let Some(q) = all.intersect(&fp) else {
                                    continue;
                                };
                                image_tex = Some(self.image(gl, images, *resource_id, img)?);
                                push(
                                    &mut self.instances,
                                    &Inst {
                                        quad: quad(&q),
                                        shape: [p.rx, p.ry, p.kx, p.ky],
                                        extra: [0.0; 2],
                                        color: 0,
                                        kind: KIND_IMAGE,
                                        clip,
                                    },
                                );
                            }
                        },
                        Op::Sprite {
                            x,
                            y,
                            w,
                            h,
                            resource_id,
                            src,
                            flags,
                        } => {
                            // One the software pass could not draw left no
                            // footprint and never comes here; the image and
                            // the rectangle are asked for again all the
                            // same, as this is where the texels are named
                            // (SPEC-D.3.4).
                            let Ok(img) = images.get(*resource_id) else {
                                continue;
                            };
                            let Some(source) = raster::Source::part(img, *src, *flags) else {
                                continue;
                            };
                            let Some(p) = raster::SpritePlace::new(*x, *y, *w, *h, s, cw, ch)
                            else {
                                continue;
                            };
                            let Some(q) = p.pixels().intersect(&fp) else {
                                continue;
                            };
                            if !matches!(self.sprites, Some(Ok(_))) {
                                return Err(GlError::Unsupported(
                                    "a sprite, on a context whose integers are not known to be the reference's",
                                ));
                            }
                            let across = p.walk_x(q.x0, source.w);
                            let down = p.walk_y(q.y0, source.h);
                            if across.span >= SPRITE_MAX_SPAN
                                || down.span >= SPRITE_MAX_SPAN
                                || edges.len() + 3 > most_edges
                            {
                                return Err(GlError::Unsupported(
                                    "a sprite beyond the shader's integers",
                                ));
                            }
                            let first = edges.len();
                            edges.push(ints(across.first, across.rest, across.span, across.step));
                            edges.push(ints(down.first, down.rest, down.span, down.step));
                            edges.push(ints(
                                i64::from(q.x0),
                                i64::from(q.y0),
                                i64::from(source.x0),
                                i64::from(source.y0),
                            ));
                            image_tex = Some(self.image(gl, images, *resource_id, img)?);
                            push(
                                &mut self.instances,
                                &Inst {
                                    quad: quad(&q),
                                    shape: [first as f32, 0.0, 0.0, 0.0],
                                    extra: [f32::from(*flags), 0.0],
                                    color: 0,
                                    kind: KIND_SPRITE,
                                    clip,
                                },
                            );
                        }
                        Op::Picture {
                            x,
                            y,
                            w,
                            h,
                            resource_id,
                            src,
                            tint,
                        } => {
                            // As for a sprite: one that is not drawn left no
                            // footprint, and is looked at again all the same
                            // (SPEC-L.34.4).
                            let Ok(img) = images.get(*resource_id) else {
                                continue;
                            };
                            if raster::Source::part(img, *src, 0).is_none() {
                                continue;
                            }
                            let Some(p) = PicturePlace::new(*x, *y, *w, *h, s, cw, ch) else {
                                continue;
                            };
                            let Some(q) = p.on.intersect(&fp) else {
                                continue;
                            };
                            let picture = images.pictures.get(*resource_id, img, *src, &p);
                            image_tex = Some(self.picture(gl, &picture)?);
                            let (ox, oy) = p.origin();
                            push(
                                &mut self.instances,
                                &Inst {
                                    quad: quad(&q),
                                    shape: [ox as f32, oy as f32, 0.0, 0.0],
                                    extra: [0.0; 2],
                                    color: *tint,
                                    kind: KIND_PICTURE,
                                    clip,
                                },
                            );
                        }
                        // The 3D layer, drawn under the list
                        // (SPEC-D.4.1): never a footprint, so never here.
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
                        | Op::Clouds(_) => {}
                        // Sealed text is drawn on the CPU and uploaded:
                        // its glyphs are the window's own (SPEC-K.3.1).
                        Op::Letter(_) | Op::Compose(_) | Op::Find(_) => {
                            return Err(GlError::Unsupported("sealed text"));
                        }
                        Op::Text { .. } => {
                            let Some(Some(t)) = f.text_ops.get(i) else {
                                continue;
                            };
                            let Some(at) = self.atlas.run(&t.run, glyphs, keys, &mut self.stats)?
                            else {
                                return Ok(None);
                            };
                            for (g, &(ax, ay)) in t.run.glyphs.iter().zip(at.iter()) {
                                let img = &glyphs[g.image as usize];
                                let gb = Pixels {
                                    x0: g.x,
                                    y0: g.y,
                                    x1: g.x.saturating_add(img.placement.width as i32),
                                    y1: g.y.saturating_add(img.placement.height as i32),
                                };
                                let Some(q) = gb.intersect(&fp) else {
                                    continue;
                                };
                                if (ax, ay) == NO_BITMAP {
                                    continue;
                                }
                                push(
                                    &mut self.instances,
                                    &Inst {
                                        quad: quad(&q),
                                        shape: [ax as f32, ay as f32, 0.0, 0.0],
                                        extra: [g.x as f32, g.y as f32],
                                        color: t.color,
                                        kind: KIND_GLYPH,
                                        clip,
                                    },
                                );
                            }
                        }
                        Op::Path {
                            color,
                            stroke_w,
                            cmds,
                        } => {
                            // A polygon the shader fills from its edges,
                            // or one the reference draws nothing of.
                            let first = edges.len();
                            let ours = if self.fills
                                && *stroke_w <= 0.0
                                && first + fill::MAX_EDGES <= most_edges
                                && fill::polygon_points(cmds, s, &mut self.points)
                            {
                                fill::polygon_edges(&self.points, (cw, ch), &mut edges)
                            } else {
                                None
                            };
                            // What the shader walks for it: its edges
                            // for every pixel of its footprint.
                            let ours = match ours {
                                Some(n) if n > 0 => {
                                    let work = fp.area().saturating_mul(n as u64);
                                    if fill_work.saturating_add(work) > fill_room {
                                        edges.truncate(first);
                                        None
                                    } else {
                                        fill_work += work;
                                        Some(n)
                                    }
                                }
                                other => other,
                            };
                            match ours {
                                Some(0) => continue,
                                Some(n) => {
                                    fills += 1;
                                    push(
                                        &mut self.instances,
                                        &Inst {
                                            quad: quad(&fp),
                                            shape: [first as f32, n as f32, 0.0, 0.0],
                                            extra: [0.0; 2],
                                            color: *color,
                                            kind: KIND_FILL,
                                            clip,
                                        },
                                    );
                                }
                                None => {
                                    let Some((ax, ay)) = paths.add(cmds, *stroke_w, s, &fp)? else {
                                        continue;
                                    };
                                    coverage_paths += 1;
                                    push(
                                        &mut self.instances,
                                        &Inst {
                                            quad: quad(&fp),
                                            shape: [ax as f32, ay as f32, 0.0, 0.0],
                                            extra: [fp.x0 as f32, fp.y0 as f32],
                                            color: *color,
                                            kind: KIND_PATH,
                                            clip,
                                        },
                                    );
                                }
                            }
                        }
                        Op::ClipPush { .. } | Op::ClipPop => unreachable!("handled above"),
                    }
                    let added = (self.instances.len() - before) / INSTANCE_BYTES;
                    if let Some(tex) = image_tex {
                        if current.is_some_and(|c| c != tex) {
                            // A new image texture: the instances so far are
                            // one draw.
                            batches.push((start, count, current));
                            start += count;
                            count = 0;
                        }
                        current = Some(tex);
                    }
                    count += added;
                }
            }
        }
        batches.push((start, count, current));
        Ok(Some(Built {
            batches,
            clip_table,
            paths,
            edges,
            fills,
            coverage_paths,
        }))
    }

    /// The texture of decoded image `id`, uploaded on first use.
    fn image(
        &mut self,
        gl: &dyn gles::Gl,
        images: &ImageCache,
        id: u16,
        img: &RgbaImage,
    ) -> Result<gles::Texture, GlError> {
        let key = (images.id(), id);
        let frame = self.frame;
        if let Some((t, used)) = self.images.get_mut(&key) {
            *used = frame;
            return Ok(*t);
        }
        if img.width as i32 > self.max_texture || img.height as i32 > self.max_texture {
            return Err(GlError::Unsupported("an image larger than the textures"));
        }
        // SAFETY: `gl` is current (the contract of `new`); the data is
        // width × height × 4 bytes (`RgbaImage`).
        let t = unsafe {
            let t = texture(gl)?;
            gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
            gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
            gl.tex_image_2d(
                gles::TEXTURE_2D,
                0,
                gles::RGBA8 as i32,
                img.width as i32,
                img.height as i32,
                0,
                gles::RGBA,
                gles::UNSIGNED_BYTE,
                gles::PixelUnpackData::Slice(Some(&img.data)),
            );
            t
        };
        self.stats.upload_bytes += img.data.len();
        self.images.insert(key, (t, frame));
        Ok(t)
    }

    /// The texture of a filtered picture, uploaded the first time.
    fn picture(
        &mut self,
        gl: &dyn gles::Gl,
        picture: &crate::picture::Filtered,
    ) -> Result<gles::Texture, GlError> {
        let frame = self.frame;
        if let Some((t, _, used)) = self.pictures.get_mut(&picture.id) {
            *used = frame;
            return Ok(*t);
        }
        let (w, h) = (picture.w as i32, picture.h as i32);
        if w > self.max_texture || h > self.max_texture {
            return Err(GlError::Unsupported("a picture larger than the textures"));
        }
        // SAFETY: `gl` is current (the contract of `new`); the data is
        // width × height × 4 bytes (`Filtered`).
        let t = unsafe {
            let t = texture(gl)?;
            gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
            gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
            gl.tex_image_2d(
                gles::TEXTURE_2D,
                0,
                gles::RGBA8 as i32,
                w,
                h,
                0,
                gles::RGBA,
                gles::UNSIGNED_BYTE,
                gles::PixelUnpackData::Slice(Some(&picture.data)),
            );
            t
        };
        self.stats.upload_bytes += picture.data.len();
        self.pictures
            .insert(picture.id, (t, picture.data.len(), frame));
        Ok(t)
    }

    /// The page framebuffer at `w` × `h`, made or remade.
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    unsafe fn ensure_page(&mut self, gl: &dyn gles::Gl, w: u32, h: u32) -> Result<(), GlError> {
        if self.page.as_ref().is_some_and(|p| (p.w, p.h) == (w, h)) {
            return Ok(());
        }
        if let Some(p) = self.page.take() {
            gl.delete_framebuffer(p.fbo);
            gl.delete_texture(p.tex);
        }
        let tex = texture(gl)?;
        gl.tex_image_2d(
            gles::TEXTURE_2D,
            0,
            gles::RGBA8 as i32,
            w as i32,
            h as i32,
            0,
            gles::RGBA,
            gles::UNSIGNED_BYTE,
            gles::PixelUnpackData::Slice(None),
        );
        let fbo = gl.create_framebuffer().map_err(GlError::Setup)?;
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            gles::FRAMEBUFFER,
            gles::COLOR_ATTACHMENT0,
            gles::TEXTURE_2D,
            Some(tex),
            0,
        );
        let status = gl.check_framebuffer_status(gles::FRAMEBUFFER);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        if status != gles::FRAMEBUFFER_COMPLETE {
            return Err(GlError::Setup(format!("framebuffer 0x{status:04X}")));
        }
        self.page = Some(Page { fbo, tex, w, h });
        Ok(())
    }

    /// Send the atlas rows new glyphs went to.
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    unsafe fn upload_atlas(&mut self, gl: &dyn gles::Gl) {
        let Some(d) = self.atlas.dirty.take() else {
            return;
        };
        gl.bind_texture(gles::TEXTURE_2D, Some(self.atlas.tex));
        gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
        gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
        let rows = &self.atlas.shadow[(d.y0 * ATLAS_SIDE) as usize..(d.y1 * ATLAS_SIDE) as usize];
        gl.tex_sub_image_2d(
            gles::TEXTURE_2D,
            0,
            0,
            d.y0,
            ATLAS_SIDE,
            d.y1 - d.y0,
            gles::RED,
            gles::UNSIGNED_BYTE,
            gles::PixelUnpackData::Slice(Some(rows)),
        );
        self.stats.upload_bytes += rows.len();
    }

    /// Send the clip table: two RGBA32F texels per entry.
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    unsafe fn upload_clips(&mut self, gl: &dyn gles::Gl, table: &[f32]) {
        let entries = table.len() / 8;
        let rows = entries.div_ceil(CLIPS_PER_ROW).max(1);
        let mut data = table.to_vec();
        data.resize(rows * CLIPS_PER_ROW * 8, 0.0);
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_ne_bytes()).collect();
        gl.bind_texture(gles::TEXTURE_2D, Some(self.clips));
        gl.tex_image_2d(
            gles::TEXTURE_2D,
            0,
            gles::RGBA32F as i32,
            (CLIPS_PER_ROW * 2) as i32,
            rows as i32,
            0,
            gles::RGBA,
            gles::FLOAT,
            gles::PixelUnpackData::Slice(Some(&bytes)),
        );
        self.stats.upload_bytes += bytes.len();
    }

    /// Send the edge table: one RGBA32I texel per edge (x, step, first
    /// sub-row, last sub-row), whole rows.
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    unsafe fn upload_edges(&mut self, gl: &dyn gles::Gl, edges: &[Edge]) {
        let rows = edges.len().div_ceil(EDGES_PER_ROW).max(1);
        let mut bytes: Vec<u8> = Vec::with_capacity(rows * EDGES_PER_ROW * 16);
        for e in edges {
            for v in [e.x, e.dx, e.first_y, e.last_y] {
                bytes.extend_from_slice(&v.to_ne_bytes());
            }
        }
        bytes.resize(rows * EDGES_PER_ROW * 16, 0);
        gl.bind_texture(gles::TEXTURE_2D, Some(self.edges));
        gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 4);
        gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
        gl.tex_image_2d(
            gles::TEXTURE_2D,
            0,
            gles::RGBA32I as i32,
            EDGES_PER_ROW as i32,
            rows as i32,
            0,
            gles::RGBA_INTEGER,
            gles::INT,
            gles::PixelUnpackData::Slice(Some(&bytes)),
        );
        gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
        self.stats.upload_bytes += bytes.len();
    }

    /// Send the frame's path coverage.
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    unsafe fn upload_paths(&mut self, gl: &dyn gles::Gl, paths: &PathAtlas) {
        let h = paths.used.max(1);
        // The atlas holds exactly its rows; only an empty one is padded
        // to the one row a texture must have.
        let mut data = std::borrow::Cow::Borrowed(paths.data.as_slice());
        if data.len() != (h * paths.w) as usize {
            data.to_mut().resize((h * paths.w) as usize, 0);
        }
        gl.bind_texture(gles::TEXTURE_2D, Some(self.paths));
        gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
        gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
        gl.tex_image_2d(
            gles::TEXTURE_2D,
            0,
            gles::R8 as i32,
            paths.w,
            h,
            0,
            gles::RED,
            gles::UNSIGNED_BYTE,
            gles::PixelUnpackData::Slice(Some(&data[..])),
        );
        self.stats.upload_bytes += data.len();
    }

    /// The page as drawn, read back (for the equivalence tests): `None`
    /// before the first page.
    pub fn read_page(&self, gl: &dyn gles::Gl) -> Option<RgbaImage> {
        let page = self.page.as_ref()?;
        let (w, h) = (page.w as usize, page.h as usize);
        let mut data = vec![0u8; w * h * 4];
        // SAFETY: `gl` is current; `data` holds w × h RGBA texels.
        unsafe {
            gl.bind_framebuffer(gles::READ_FRAMEBUFFER, Some(page.fbo));
            gl.pixel_store_i32(gles::PACK_ALIGNMENT, 1);
            gl.read_pixels(
                0,
                0,
                w as i32,
                h as i32,
                gles::RGBA,
                gles::UNSIGNED_BYTE,
                gles::PixelPackData::Slice(Some(&mut data)),
            );
            gl.bind_framebuffer(gles::READ_FRAMEBUFFER, None);
        }
        // GL rows run bottom up; the canvas's top down.
        let mut out = vec![0u8; w * h * 4];
        for y in 0..h {
            out[y * w * 4..(y + 1) * w * 4]
                .copy_from_slice(&data[(h - 1 - y) * w * 4..(h - y) * w * 4]);
        }
        Some(RgbaImage {
            width: page.w,
            height: page.h,
            data: out,
        })
    }

    /// The window as composited: the `width` × `height` pixels of the
    /// default framebuffer that [`GlRaster::present`] draws a frame of
    /// that size on, read back before they are shown (for the tests of
    /// `present`; after a swap the content is not defined). The alpha
    /// read is the framebuffer's own, 255 where it has none.
    pub fn read_window(&self, gl: &dyn gles::Gl, width: u32, height: u32) -> RgbaImage {
        let (w, h) = (width as usize, height as usize);
        let mut data = vec![0u8; w * h * 4];
        // SAFETY: `gl` is current; `data` holds w × h RGBA texels.
        unsafe {
            gl.bind_framebuffer(gles::READ_FRAMEBUFFER, None);
            gl.pixel_store_i32(gles::PACK_ALIGNMENT, 1);
            gl.read_pixels(
                0,
                0,
                w as i32,
                h as i32,
                gles::RGBA,
                gles::UNSIGNED_BYTE,
                gles::PixelPackData::Slice(Some(&mut data)),
            );
        }
        // GL rows run bottom up; the window's top down.
        let mut out = vec![0u8; w * h * 4];
        for y in 0..h {
            out[y * w * 4..(y + 1) * w * 4]
                .copy_from_slice(&data[(h - 1 - y) * w * 4..(h - y) * w * 4]);
        }
        RgbaImage {
            width,
            height,
            data: out,
        }
    }

    /// Put a frame drawn on the CPU into the page framebuffer (a frame
    /// the pipeline does not draw, [`GlError::Unsupported`]).
    pub fn upload_page(&mut self, gl: &dyn gles::Gl, img: &RgbaImage) -> Result<(), GlError> {
        // SAFETY: `gl` is current; the rows are reversed into GL order
        // and are width × 4 bytes each.
        unsafe {
            self.ensure_page(gl, img.width, img.height)?;
            let page = self.page.as_ref().expect("made above");
            let row = img.width as usize * 4;
            let mut flipped = vec![0u8; img.data.len()];
            for y in 0..img.height as usize {
                let src = (img.height as usize - 1 - y) * row;
                flipped[y * row..(y + 1) * row].copy_from_slice(&img.data[src..src + row]);
            }
            gl.bind_texture(gles::TEXTURE_2D, Some(page.tex));
            gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
            gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
            gl.tex_sub_image_2d(
                gles::TEXTURE_2D,
                0,
                0,
                0,
                img.width as i32,
                img.height as i32,
                gles::RGBA,
                gles::UNSIGNED_BYTE,
                gles::PixelUnpackData::Slice(Some(&flipped)),
            );
        }
        gl_error(gl, "page upload")
    }

    /// Present on the default framebuffer, `width` × `height`: the page
    /// at `page_at` (physical pixels, top-left), cut to `clip` (left,
    /// top, width, height), then `frame` over everything with its alpha
    /// (the shell's frame, transparent where the page shows). Only the
    /// rows `changed` (top-down, `y0..y1`) of `frame` are sent again; a new
    /// size sends all of it.
    pub fn present(
        &mut self,
        gl: &dyn gles::Gl,
        frame: &RgbaImage,
        changed: Option<(u32, u32)>,
        page_at: Option<PageAt>,
    ) -> Result<(), GlError> {
        let (w, h) = (frame.width, frame.height);
        // SAFETY: `gl` is current; every upload slice is a whole number
        // of frame rows.
        unsafe {
            let fresh = !self.overlay.as_ref().is_some_and(|o| (o.w, o.h) == (w, h));
            if fresh {
                if let Some(o) = self.overlay.take() {
                    gl.delete_texture(o.tex);
                }
                let tex = texture(gl)?;
                gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
                gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
                gl.tex_image_2d(
                    gles::TEXTURE_2D,
                    0,
                    gles::RGBA8 as i32,
                    w as i32,
                    h as i32,
                    0,
                    gles::RGBA,
                    gles::UNSIGNED_BYTE,
                    gles::PixelUnpackData::Slice(Some(&frame.data)),
                );
                self.overlay = Some(Overlay { tex, w, h });
            } else if let (Some((y0, y1)), Some(o)) = (changed, &self.overlay) {
                let row = w as usize * 4;
                gl.bind_texture(gles::TEXTURE_2D, Some(o.tex));
                gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
                gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
                gl.tex_sub_image_2d(
                    gles::TEXTURE_2D,
                    0,
                    0,
                    y0 as i32,
                    w as i32,
                    (y1 - y0) as i32,
                    gles::RGBA,
                    gles::UNSIGNED_BYTE,
                    gles::PixelUnpackData::Slice(Some(
                        &frame.data[y0 as usize * row..y1 as usize * row],
                    )),
                );
            }
            let o = self.overlay.as_ref().expect("made above").tex;
            self.compose(gl, w, h, page_at, Some(o));
        }
        gl_error(gl, "present")
    }

    /// Present the page alone on the default framebuffer, `width` ×
    /// `height`, its top-left corner at the framebuffer's and nothing over
    /// it: [`GlRaster::present`] without a frame, for a window that is the
    /// page and nothing else (the web view's canvas, docs/webb/W3.md).
    pub fn present_page(
        &mut self,
        gl: &dyn gles::Gl,
        width: u32,
        height: u32,
    ) -> Result<(), GlError> {
        let at = PageAt {
            x: 0,
            y: 0,
            clip: (0, 0, i64::from(width), i64::from(height)),
        };
        // SAFETY: `gl` is current (the contract of `new`).
        unsafe { self.compose(gl, width, height, Some(at), None) };
        gl_error(gl, "present")
    }

    /// The default framebuffer, `w` × `h`, cleared white, the page at
    /// `page_at` cut to its clip, and `overlay` over everything with its
    /// alpha.
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    unsafe fn compose(
        &self,
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
        page_at: Option<PageAt>,
        overlay: Option<gles::Texture>,
    ) {
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        gl.viewport(0, 0, w as i32, h as i32);
        gl.disable(gles::DEPTH_TEST);
        gl.disable(gles::SCISSOR_TEST);
        gl.clear_color(1.0, 1.0, 1.0, 1.0);
        gl.clear(gles::COLOR_BUFFER_BIT);
        gl.use_program(Some(self.blit));
        let loc = |n: &str| gl.get_uniform_location(self.blit, n);
        gl.uniform_2_f32(loc("u_size").as_ref(), w as f32, h as f32);
        gl.uniform_1_f32(loc("u_height").as_ref(), h as f32);
        gl.uniform_1_i32(loc("u_tex").as_ref(), 0);
        gl.active_texture(gles::TEXTURE0);
        gl.bind_vertex_array(Some(self.vao));
        for loc in 0..5 {
            gl.disable_vertex_attrib_array(loc);
        }
        if let (
            Some(PageAt {
                x: px,
                y: py,
                clip: (cx, cy, cw, ch),
            }),
            Some(page),
        ) = (page_at, &self.page)
        {
            gl.disable(gles::BLEND);
            gl.enable(gles::SCISSOR_TEST);
            gl.scissor(
                cx as i32,
                h as i32 - (cy + ch) as i32,
                cw.max(0) as i32,
                ch.max(0) as i32,
            );
            gl.bind_texture(gles::TEXTURE_2D, Some(page.tex));
            gl.uniform_4_f32(
                loc("u_rect").as_ref(),
                px as f32,
                py as f32,
                (px + i64::from(page.w)) as f32,
                (py + i64::from(page.h)) as f32,
            );
            gl.uniform_2_f32(loc("u_origin").as_ref(), px as f32, py as f32);
            gl.uniform_1_i32(loc("u_flip").as_ref(), 1);
            gl.draw_arrays(gles::TRIANGLE_STRIP, 0, 4);
            gl.disable(gles::SCISSOR_TEST);
        }
        if let Some(o) = overlay {
            gl.enable(gles::BLEND);
            gl.blend_func(gles::ONE, gles::ONE_MINUS_SRC_ALPHA);
            gl.bind_texture(gles::TEXTURE_2D, Some(o));
            gl.uniform_4_f32(loc("u_rect").as_ref(), 0.0, 0.0, w as f32, h as f32);
            gl.uniform_2_f32(loc("u_origin").as_ref(), 0.0, 0.0);
            gl.uniform_1_i32(loc("u_flip").as_ref(), 0);
            gl.draw_arrays(gles::TRIANGLE_STRIP, 0, 4);
        }
        gl.bind_vertex_array(None);
    }
}

/// `(first instance, instances, image texture)` of one draw call.
type Batch = (usize, usize, Option<gles::Texture>);

/// The coverage of the frame's paths, packed into one R8 texture.
struct PathAtlas {
    shelves: Shelves,
    data: Vec<u8>,
    w: i32,
    used: i32,
}

impl PathAtlas {
    /// An empty atlas `w` texels wide that may grow to `max_h` rows: what
    /// the texture it is uploaded as can be. Past that a frame has more
    /// path coverage than the GPU path holds, and [`PathAtlas::add`]
    /// says so (the frame is then the CPU path's).
    fn new(w: i32, max_h: i32) -> Self {
        Self {
            shelves: Shelves::new(w, max_h),
            data: Vec::new(),
            w,
            used: 0,
        }
    }

    /// Rasterize a path's coverage over its footprint `fp` with tiny-skia,
    /// by the call the reference draws it with (`fill_path` for a fill,
    /// `stroke_path` for a stroke), and place it; `None` when nothing is
    /// covered.
    fn add(
        &mut self,
        cmds: &[PathCmd],
        stroke_w: f32,
        s: f32,
        fp: &Pixels,
    ) -> Result<Option<(i32, i32)>, GlError> {
        let (w, h) = (fp.x1 - fp.x0, fp.y1 - fp.y0);
        if w > self.w {
            return Err(GlError::Unsupported("a path wider than the textures"));
        }
        let mut pb = PathBuilder::new();
        for c in cmds {
            match *c {
                PathCmd::MoveTo(x, y) => pb.move_to(x, y),
                PathCmd::LineTo(x, y) => pb.line_to(x, y),
                PathCmd::QuadTo { ctrl, to } => pb.quad_to(ctrl.0, ctrl.1, to.0, to.1),
                PathCmd::Close => pb.close(),
            }
        }
        let Some(path) = pb.finish() else {
            return Ok(None);
        };
        let to_mask = Transform::from_scale(s, s).post_translate(-fp.x0 as f32, -fp.y0 as f32);
        let coverage: Vec<u8> = if stroke_w > 0.0 {
            // The reference strokes with `Pixmap::stroke_path`, and that
            // draws a stroke at most a pixel wide as a hairline, without
            // joins, not as its outline filled: the outline's miter
            // joins put coverage past a sharp corner where the reference
            // has none (granskning 0011:4: 133 levels off at the corners
            // of the triangles of `rymd`, which are filled and then
            // stroked one pixel wide). So the same call here, in opaque
            // white on a transparent scratch of the footprint's size: its
            // alpha is the stroke's coverage, hairline or not.
            let stroke = Stroke {
                width: stroke_w,
                ..Stroke::default()
            };
            let Some(mut scratch) = Pixmap::new(w as u32, h as u32) else {
                return Ok(None);
            };
            let mut white = Paint::default();
            white.set_color(Color::WHITE);
            white.anti_alias = true;
            scratch.stroke_path(&path, &white, &stroke, to_mask, None);
            scratch.data().chunks_exact(4).map(|p| p[3]).collect()
        } else {
            let Some(outline) = path.transform(to_mask) else {
                return Ok(None);
            };
            let Some(mut mask) = Mask::new(w as u32, h as u32) else {
                return Ok(None);
            };
            mask.fill_path(&outline, FillRule::Winding, true, Transform::identity());
            mask.data().to_vec()
        };
        let Some((x, y)) = self.shelves.place(w, h) else {
            return Err(GlError::Unsupported("too many paths"));
        };
        let need = ((y + h + 1) * self.w) as usize;
        if self.data.len() < need {
            self.data.resize(need, 0);
        }
        for row in 0..h {
            let src = &coverage[(row * w) as usize..((row + 1) * w) as usize];
            let at = ((y + row) * self.w + x) as usize;
            self.data[at..at + w as usize].copy_from_slice(src);
        }
        self.used = self.used.max(y + h + 1);
        Ok(Some((x, y)))
    }
}

/// The blit program, for the page and the window's frame.
///
/// # Safety
/// `gl` must be current on this thread.
unsafe fn program_blit(gl: &dyn gles::Gl, header: &str) -> Result<gles::Program, GlError> {
    program(gl, header, BLIT_VERTEX, BLIT_FRAGMENT)
}
