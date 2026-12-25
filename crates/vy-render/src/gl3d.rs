//! The 3D layer on the GPU (SPEC-D.7.7): the rules of SPEC-D.7 in two
//! shader programs, drawn into the page's framebuffer before the list's 2D
//! part is drawn over it. The reference in [`crate::scene3d`] decides what
//! is drawn: [`crate::scene3d::layer`] which meshes there are, and
//! [`crate::scene3d::charge`] how many of them fit in the frame's budget;
//! this module draws those, and nothing else.
//!
//! - The sun's shadow map is 2048 x 2048 32-bit depth, drawn from the
//!   meshes that cast, with both sides of every triangle, when something
//!   casts and something receives (SPEC-D.7.5).
//! - The frame is drawn 4 x multisampled with a depth buffer, both sides of
//!   every triangle, and resolved into the page (SPEC-D.7.2).
//! - Images and their smaller sizes are made as the reference makes them
//!   ([`crate::scene3d::Mips`]) and sampled trilinearly, repeated
//!   (SPEC-D.7.3).
//! - Light, the shadow map's 3 x 3 look-up and fog are SPEC-D.7.4–D.7.6, as
//!   the facit's shaders have them (`tools/koncept3d/shaders`), with the
//!   offset and margin of the reference.
//!
//! - A `BEND` (ABI 1.9) is bent in the vertex programs, the shadow map's
//!   and the pass before the layer's too: its joints' matrices are a row of
//!   a texture of 32-bit floats, three texels a joint, and its model's
//!   buffers have its joints and weights (SPEC-L.3.1).
//!
//! What the GPU does not draw as the reference does (the edges of a
//! triangle, a sample's colour rounded before the resolve, depth in 24 or
//! 32 bits) is within SPEC-11.3.3's tolerance; `vy-shell`'s GL tests hold
//! the GPU to it.

use std::collections::HashMap;

use vy_abi::m3;
use vy_glsl::{
    BEND, BLUR, COMPOSITE, DEPTHS_FRAGMENT, DEPTHS_VERTEX, DOWN, EDGES, FOCUS_APPLY, FOCUS_BLUR,
    FOCUS_COMMON, FOCUS_DOWN, FOCUS_FIRST, FRAGMENT, HOLES, IMAGE_ROWS, INK, INSTANCE, OCCLUSION,
    POST_VERTEX, SHADOW_CUT_FRAGMENT, SHADOW_FRAGMENT, SHADOW_VERTEX, SHAFTS, SHARPEN, SMOOTH,
    SURFACE, VERTEX, WIDEN, WIND,
};

use crate::gl::GlError;
use crate::gles;
use crate::scene3d::{self, Layer, Sun};
use crate::ImageCache;

const SIDE: i32 = m3::SHADOW_MAP_SIDE as i32;

/// Page frames a model or an image may go undrawn before its buffers are
/// let go. The frames are every page frame the window draws, with a layer
/// or without (granskning 0037, fynd 2).
const TTL_FRAMES: u64 = 600;

/// The attributes of every program that draws a model, in the order of
/// the locations its buffers have.
const ATTRIBUTES: [&str; 13] = [
    "in_pos",
    "in_norm",
    "in_uv",
    "in_col",
    "in_joints",
    "in_weights",
    "in_m0",
    "in_m1",
    "in_m2",
    "in_n0",
    "in_n1",
    "in_n2",
    "in_tint",
];

/// Floats of an instance in the instances' buffer: three rows of the
/// matrix, three columns of the normal matrix and the tint.
const INSTANCE_FLOATS: usize = 12 + 9 + 3;
/// The location of the first instance attribute, after [`ATTRIBUTES`]'s
/// own six.
const INSTANCE_AT: u32 = 6;

/// Texels a row of the joints' texture has: three for each of 256 joints
/// (SPEC-L.2.1). The joints of a frame's `BEND` lie one after the other
/// along the rows, so the texture has at most the 256 rows that the 65 536
/// joints of a list fill (SPEC-L.2.3), 3 MiB (granskning 0150, fynd 4).
const JOINT_TEXELS: i32 = 3 * m3::MAX_JOINTS as i32;
/// The most rows of the joints' texture.
const JOINT_ROWS: i32 = 3 * m3::MAX_LIST_JOINTS as i32 / JOINT_TEXELS;
/// The texture unit the joints' texture is read from.
const JOINTS_UNIT: i32 = 3;
/// SPEC-L.7.4: the unit a TOON's lines are read from when they are laid
/// into the layer, one of their own beside those of the layer's program.
const INK_UNIT: u32 = 8;
/// The texture unit of a MATTER's map in the layer's program (SPEC-L.19.1).
const MAP_UNIT: u32 = 4;
/// The texture unit of a MIRROR's image in the layer's program
/// (SPEC-L.23.2).
const MIRROR_UNIT: u32 = 5;
/// The texture unit of a FAR's shadow map in the layer's program
/// (SPEC-L.25.2).
const FAR_UNIT: u32 = 6;
/// The texture unit of a CLOUDS's image in the layer's program
/// (SPEC-L.31.2); the finishing passes, other programs, read the lines
/// there.
const CLOUDS_UNIT: u32 = 7;

/// A texture with a framebuffer that draws into it.
struct Target {
    tex: gles::Texture,
    fbo: gles::Framebuffer,
    w: i32,
    h: i32,
}

/// What the layer in linear light needs after the frame: the programs of
/// the glow and the curve, the resolved frame and the glow's sizes, each
/// blurred through a second texture of its size.
struct Post {
    down: gles::Program,
    blur: gles::Program,
    composite: gles::Program,
    /// ABI 1.9: the evened edges of a TOON's picture (SPEC-L.7.5), and the
    /// picture before them, in bytes, made the first time a layer has one.
    even: gles::Program,
    bytes: Option<Target>,
    vao: gles::VertexArray,
    /// The frame and its sizes, for a window of `size`.
    size: (u32, u32),
    hdr: Option<Target>,
    levels: Vec<[Target; 2]>,
    /// ABI 1.6: the programs and pictures of SPEC appendix I, made the
    /// first time a layer has them.
    shade: Option<Shading>,
}

/// The programs of SPEC appendix I and their pictures for a window of
/// `size`: the pass before the layer with its depth, the shadow in corners
/// before and after it is smoothed, the shafts, and the finished picture
/// before it is sharpened.
struct Shading {
    depths_program: gles::Program,
    occlusion: gles::Program,
    smooth: gles::Program,
    shafts: gles::Program,
    sharpen: gles::Program,
    /// ABI 1.9: the edges of a TOON's lines and their widening
    /// (SPEC-L.7.3).
    edges: gles::Program,
    widen: gles::Program,
    ink_program: gles::Program,
    /// ABI 1.9: the passes of a FOCUS's soft part (SPEC-L.9.2, SPEC-L.9.3).
    focus_first: gles::Program,
    focus_down: gles::Program,
    focus_blur: gles::Program,
    focus_apply: gles::Program,
    size: (u32, u32),
    depths: Option<(Target, gles::Renderbuffer)>,
    raw: Option<Target>,
    ao: Option<Target>,
    rays: Option<Target>,
    graded: Option<Target>,
    /// The lines: the edges, then widened along the rows into the second
    /// and along the columns back into the first.
    ink: Option<[Target; 2]>,
    /// A FOCUS's sizes of the soft part, each with a second texture to blur
    /// through, and the pixels moved towards it, in full floats.
    soft: Vec<[Target; 2]>,
    focused: Option<Target>,
}

/// How a drawn is drawn: a model's vertex array and its indices, or a
/// stretch of the frame's made vertices (SPEC-L.5.3), drawn in order.
#[derive(Clone, Copy)]
struct Draw {
    vao: gles::VertexArray,
    count: i32,
    /// The first made vertex; `None` for a model's indices.
    first: Option<i32>,
}

impl Draw {
    unsafe fn issue(&self, gl: &dyn gles::Gl) {
        gl.bind_vertex_array(Some(self.vao));
        match self.first {
            None => gl.draw_elements(gles::TRIANGLES, self.count, gles::UNSIGNED_SHORT, 0),
            Some(first) => gl.draw_arrays(gles::TRIANGLES, first, self.count),
        }
    }
}

/// How a drawn is drawn: alone, as the first of a `MANY`'s instances
/// drawn in one call (how many, and the first's place in the instances'
/// buffer), or as one of the rest, drawn with the first.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Lot {
    One,
    Lead(i32, i32),
    Rest,
}

/// The lots of `drawn`: each run of two or more instances of one `MANY`
/// (one op, one model, not bent, not glass or water) is drawn in one
/// call; and the instances' data, [`INSTANCE_FLOATS`] each.
///
/// `deep` says how deep in the picture the far side of each is
/// ([`depths`]): a run's instances lie with the nearest first.
fn lots(drawn: &[scene3d::Drawn], deep: &[f32]) -> (Vec<Lot>, Vec<f32>) {
    let mut lots = vec![Lot::One; drawn.len()];
    let mut data = Vec::new();
    let plain = |d: &scene3d::Drawn| {
        d.made.is_none() && d.joints.is_none() && d.water.is_none() && d.blend.is_none()
    };
    let mut i = 0;
    while i < drawn.len() {
        let mut j = i + 1;
        while j < drawn.len()
            && plain(&drawn[i])
            && plain(&drawn[j])
            && drawn[j].at() == drawn[i].at()
            && matches!((drawn[i].source, drawn[j].source), (Some(a), Some(b)) if std::sync::Arc::ptr_eq(a, b))
        {
            j += 1;
        }
        if j - i >= 2 {
            let base = (data.len() / INSTANCE_FLOATS) as i32;
            let mut near: Vec<usize> = (i..j).collect();
            near.sort_by(|&a, &b| deep[a].total_cmp(&deep[b]));
            for d in near.into_iter().map(|k| &drawn[k]) {
                let m = d.mesh.matrix;
                data.extend_from_slice(&m);
                data.extend_from_slice(&normal_cols(&m));
                data.extend_from_slice(&d.mesh.tint);
            }
            lots[i] = Lot::Lead((j - i) as i32, base);
            for lot in &mut lots[i + 1..j] {
                *lot = Lot::Rest;
            }
        }
        i = j;
    }
    (lots, data)
}

/// How deep along the line of sight `view` has the far side of each drawn:
/// of the ball round its model, where its matrix puts it.
fn depths(drawn: &[scene3d::Drawn], view: &[f32; 12], images: &ImageCache) -> Vec<f32> {
    let deep = |d: &scene3d::Drawn| {
        let rough = d.source.and_then(|_| images.models.rough(d.mesh.model));
        let (mid, r) = rough.and_then(|r| r.ball()).unwrap_or(([0.0; 3], 0.0));
        let m = &d.mesh.matrix;
        let q = scene3d::apply(m, mid);
        // The longest of the matrix's columns: enough to sort by.
        let col = |c: usize| (0..3).map(|k| m[4 * k + c] * m[4 * k + c]).sum::<f32>();
        let size = col(0).max(col(1)).max(col(2)).sqrt();
        scene3d::apply(view, q)[2] + r * size
    };
    drawn.iter().map(deep).collect()
}

/// `order` with what covers what is behind it drawn from the front to the
/// back, so that a pixel is coloured once and not for each thing that
/// stands in it: only what is whole, whose order says nothing, and each
/// side of `split`, where the lines are drawn, for itself. A run goes by
/// its nearest.
fn from_the_front(
    order: &mut [usize],
    split: usize,
    drawn: &[scene3d::Drawn],
    lots: &[Lot],
    deep: &[f32],
) {
    let key = |i: usize| match lots[i] {
        Lot::Lead(n, _) => (i..i + n as usize)
            .map(|k| deep[k])
            .fold(f32::INFINITY, f32::min),
        _ => deep[i],
    };
    let whole = |i: &usize| drawn[*i].blend.is_none() && drawn[*i].water.is_none();
    let (one, other) = order.split_at_mut(split.min(order.len()));
    for part in [one, other] {
        let n = part.iter().take_while(|i| whole(i)).count();
        part[..n].sort_by(|&a, &b| key(a).total_cmp(&key(b)));
    }
}

/// SPEC-L.29.1: `u_wind` for a drawn, its `WIND` or none.
unsafe fn set_wind(
    gl: &dyn gles::Gl,
    at: Option<&gles::UniformLocation>,
    wind: Option<vy_dl::Wind>,
) {
    match wind {
        Some(w) => gl.uniform_4_f32(at, w.x, w.z, w.phase, 1.0),
        None => gl.uniform_4_f32(at, 0.0, 0.0, 0.0, 0.0),
    }
}

/// Draws `draw` `n` times, instance `k` with the data at `base + k` of
/// the instances' buffer `vbo` (SPEC-L.17.1).
unsafe fn issue_instanced(gl: &dyn gles::Gl, draw: &Draw, n: i32, base: i32, vbo: gles::Buffer) {
    gl.bind_vertex_array(Some(draw.vao));
    gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
    let stride = (INSTANCE_FLOATS * 4) as i32;
    let mut at = base * stride;
    for (k, size) in [4, 4, 4, 3, 3, 3, 3].into_iter().enumerate() {
        let loc = INSTANCE_AT + k as u32;
        gl.enable_vertex_attrib_array(loc);
        gl.vertex_attrib_pointer_f32(loc, size, gles::FLOAT, false, stride, at);
        gl.vertex_attrib_divisor(loc, 1);
        at += size * 4;
    }
    gl.draw_elements_instanced(gles::TRIANGLES, draw.count, gles::UNSIGNED_SHORT, 0, n);
    for k in 0..7 {
        let loc = INSTANCE_AT + k;
        gl.vertex_attrib_divisor(loc, 0);
        gl.disable_vertex_attrib_array(loc);
    }
}

/// A model's buffers: its vertices and indices, and with a skin its
/// joints and weights (SPEC-L.2.1).
struct GpuModel {
    vao: gles::VertexArray,
    buffers: Vec<gles::Buffer>,
    count: i32,
    used: u64,
}

/// The multisampled frame, of the page's size: bytes, or in linear light
/// half floats.
struct Msaa {
    fbo: gles::Framebuffer,
    buffers: [gles::Renderbuffer; 2],
    w: u32,
    h: u32,
    hdr: bool,
}

/// The 3D layer's programs, shadow map, frame and buffers, one per GL
/// context; made the first time a frame has a layer.
pub(crate) struct Gl3d {
    program: gles::Program,
    shadow_program: gles::Program,
    /// The same for what a CUT has made holes in (SPEC-L.21.2).
    shadow_cut_program: gles::Program,
    shadow_map: gles::Texture,
    shadow_fbo: gles::Framebuffer,
    msaa: Option<Msaa>,
    /// A MIRROR's image (SPEC-L.23.1): its own 4 x multisampled frame and
    /// the texture it is resolved into, made the first time a layer has
    /// one.
    mirror: Option<(Msaa, Target)>,
    /// The frame it was last drawn in, and the one of `far_map`.
    mirror_used: u64,
    /// A FAR's shadow map and its framebuffer (SPEC-L.25.1), made the
    /// first time a layer has one.
    far_map: Option<(gles::Texture, gles::Framebuffer)>,
    far_used: u64,
    /// By image cache and model id: ids are never given twice in a cache
    /// (SPEC-D.5.1), and every cache has an id of its own.
    models: HashMap<(u64, u32), GpuModel>,
    /// By image cache and resource id, with their smaller sizes, and
    /// whether it is read as sRGB (in linear light, SPEC-H.3.3).
    images: HashMap<(u64, u16, bool), (gles::Texture, u64)>,
    frame: u64,
    /// The `#version` and precision lines, for the programs made later.
    header: String,
    post: Option<Post>,
    /// The joints of a frame's `BEND`, one after the other, made the first
    /// time a frame has one, with the rows it has room for (SPEC-L.3.1).
    joints: Option<(gles::Texture, i32)>,
    /// The instances of the frame's `MANY` drawn in one call each, made
    /// the first time a frame has them.
    instances: Option<gles::Buffer>,
    /// The vertices the client makes of a frame's `SPARKS` and `TRAIL`, a
    /// vertex array and its buffer, made the first time a frame has one
    /// (SPEC-L.5.3).
    made: Option<(gles::VertexArray, gles::Buffer)>,
}

/// Where the program `p` has what `HOLES` declares: `u_cut` and the three
/// of `u_edges`.
unsafe fn holes_at(gl: &dyn gles::Gl, p: gles::Program) -> [Option<gles::UniformLocation>; 4] {
    ["u_cut", "u_edges[0]", "u_edges[1]", "u_edges[2]"].map(|n| gl.get_uniform_location(p, n))
}

/// SPEC-L.21.1: the edges of what is drawn next, or none.
unsafe fn set_holes(
    gl: &dyn gles::Gl,
    at: &[Option<gles::UniformLocation>; 4],
    holes: Option<&scene3d::Holes>,
) {
    gl.uniform_1_i32(at[0].as_ref(), i32::from(holes.is_some()));
    if let Some(h) = holes {
        for (at, e) in at[1..].iter().zip(h.edges.chunks(4)) {
            let e: [f32; 4] = core::array::from_fn(|i| e.get(i).copied().unwrap_or(0.0));
            gl.uniform_4_f32(at.as_ref(), e[0], e[1], e[2], e[3]);
        }
    }
}

unsafe fn compile(
    gl: &dyn gles::Gl,
    header: &str,
    vertex: &str,
    fragment: &str,
    attributes: &[&str],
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
                "3D layer shader: {}",
                gl.get_shader_info_log(sh)
            )));
        }
        gl.attach_shader(p, sh);
        shaders.push(sh);
    }
    for (i, name) in attributes.iter().enumerate() {
        gl.bind_attrib_location(p, i as u32, name);
    }
    gl.link_program(p);
    for sh in shaders {
        gl.detach_shader(p, sh);
        gl.delete_shader(sh);
    }
    if !gl.get_program_link_status(p) {
        return Err(GlError::Setup(format!(
            "3D layer link: {}",
            gl.get_program_info_log(p)
        )));
    }
    Ok(p)
}

/// The normal matrix of `m` (SPEC-D.7.4) as GL's 3 x 3, column by column.
fn normal_cols(m: &[f32; 12]) -> [f32; 9] {
    let nm = scene3d::normal_matrix(m);
    let mut cols = [0.0f32; 9];
    for c in 0..3 {
        for r in 0..3 {
            cols[c * 3 + r] = nm[r][c];
        }
    }
    cols
}

/// A row-major 3 x 4 matrix as GL's 4 x 4, column by column.
fn mat4(m: &[f32; 12]) -> [f32; 16] {
    let mut out = [0.0; 16];
    for c in 0..4 {
        for r in 0..3 {
            out[c * 4 + r] = m[4 * r + c];
        }
    }
    out[15] = 1.0;
    out
}

/// Eye to clip in a `w` x `h` physical window: the focal length and centre
/// of the `SCENE` at `scale` (SPEC-D.7.1), depth from near to far.
fn projection(sc: &vy_dl::Scene, w: u32, h: u32, scale: f32) -> [f32; 16] {
    let (w, h) = (w as f32, h as f32);
    let (f, cx, cy) = (sc.focal * scale, sc.centre[0] * scale, sc.centre[1] * scale);
    let (n, fa) = (sc.near, sc.far);
    let rows = [
        [2.0 * f / w, 0.0, 2.0 * cx / w - 1.0, 0.0],
        [0.0, 2.0 * f / h, 1.0 - 2.0 * cy / h, 0.0],
        [0.0, 0.0, (fa + n) / (fa - n), -2.0 * fa * n / (fa - n)],
        [0.0, 0.0, 1.0, 0.0],
    ];
    let mut out = [0.0; 16];
    for (c, col) in out.chunks_exact_mut(4).enumerate() {
        for (r, v) in col.iter_mut().enumerate() {
            *v = rows[r][c];
        }
    }
    out
}

/// The sun's view as GL's 4 x 4 (SPEC-D.7.5).
fn light(sun: &Sun) -> [f32; 16] {
    let mut m = [0.0; 12];
    for (r, row) in sun.rows.iter().enumerate() {
        m[4 * r..4 * r + 4].copy_from_slice(row);
    }
    mat4(&m)
}

impl Gl3d {
    /// The programs and the shadow map; `header` is the pipeline's
    /// `#version` and precision lines.
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    pub(crate) unsafe fn new(gl: &dyn gles::Gl, header: &str) -> Result<Self, GlError> {
        let program = compile(
            gl,
            header,
            &format!("{BEND}{INSTANCE}{WIND}{VERTEX}"),
            &format!("{HOLES}{FRAGMENT}"),
            &ATTRIBUTES,
        )?;
        let shadow_program = compile(
            gl,
            header,
            &format!("{BEND}{INSTANCE}{WIND}{SHADOW_VERTEX}"),
            SHADOW_FRAGMENT,
            &ATTRIBUTES,
        )?;
        let shadow_cut_program = compile(
            gl,
            header,
            &format!("{BEND}{INSTANCE}{WIND}{SHADOW_VERTEX}"),
            SHADOW_CUT_FRAGMENT,
            &ATTRIBUTES,
        )?;
        let (shadow_map, shadow_fbo) = Self::new_shadow_map(gl)?;
        Ok(Self {
            program,
            shadow_program,
            shadow_cut_program,
            shadow_map,
            shadow_fbo,
            msaa: None,
            mirror: None,
            mirror_used: 0,
            far_map: None,
            far_used: 0,
            models: HashMap::new(),
            images: HashMap::new(),
            frame: 0,
            header: header.to_string(),
            post: None,
            joints: None,
            instances: None,
            made: None,
        })
    }

    /// A texture of `w` x `h` floats with a framebuffer into it, read a
    /// texel at a time: half floats for the frame, which the multisampled
    /// one is resolved into and must match, and full ones for the glow's
    /// sizes, which the exposure may take past what a half float holds
    /// (granskning 0078, fynd 3).
    unsafe fn target(gl: &dyn gles::Gl, w: i32, h: i32, full: bool) -> Result<Target, GlError> {
        if full {
            Self::target_of(gl, w, h, gles::RGBA32F, gles::RGBA, gles::FLOAT)
        } else {
            Self::target_of(gl, w, h, gles::RGBA16F, gles::RGBA, gles::HALF_FLOAT)
        }
    }

    /// A texture of `w` x `h` of `format` with a framebuffer into it, read
    /// a texel at a time.
    unsafe fn target_of(
        gl: &dyn gles::Gl,
        w: i32,
        h: i32,
        format: u32,
        channels: u32,
        kind: u32,
    ) -> Result<Target, GlError> {
        let tex = gl.create_texture().map_err(GlError::Draw)?;
        gl.bind_texture(gles::TEXTURE_2D, Some(tex));
        gl.tex_image_2d(
            gles::TEXTURE_2D,
            0,
            format as i32,
            w,
            h,
            0,
            channels,
            kind,
            gles::PixelUnpackData::Slice(None),
        );
        for (k, v) in [
            (gles::TEXTURE_MIN_FILTER, gles::NEAREST),
            (gles::TEXTURE_MAG_FILTER, gles::NEAREST),
            (gles::TEXTURE_WRAP_S, gles::CLAMP_TO_EDGE),
            (gles::TEXTURE_WRAP_T, gles::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(gles::TEXTURE_2D, k, v as i32);
        }
        let fbo = gl.create_framebuffer().map_err(GlError::Draw)?;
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
            gl.delete_framebuffer(fbo);
            gl.delete_texture(tex);
            return Err(GlError::Unsupported("a framebuffer of floats"));
        }
        Ok(Target { tex, fbo, w, h })
    }

    unsafe fn drop_target(gl: &dyn gles::Gl, t: Target) {
        gl.delete_framebuffer(t.fbo);
        gl.delete_texture(t.tex);
    }

    /// The passes after the layer in linear light, with the frame and the
    /// glow's sizes for a `w` x `h` window, made the first time and when the
    /// window changes.
    unsafe fn ensure_post(&mut self, gl: &dyn gles::Gl, w: u32, h: u32) -> Result<(), GlError> {
        if self.post.is_none() {
            let shared = |src: &str| format!("{IMAGE_ROWS}{src}");
            let header = self.header.clone();
            let down = compile(gl, &header, POST_VERTEX, &shared(DOWN), &[])?;
            let blur = compile(gl, &header, POST_VERTEX, &shared(BLUR), &[])?;
            let composite = compile(gl, &header, POST_VERTEX, &shared(COMPOSITE), &[])?;
            let even = compile(gl, &header, POST_VERTEX, &shared(crate::even::EVEN), &[])?;
            let vao = gl.create_vertex_array().map_err(GlError::Setup)?;
            self.post = Some(Post {
                down,
                blur,
                composite,
                even,
                bytes: None,
                vao,
                size: (0, 0),
                hdr: None,
                levels: Vec::new(),
                shade: None,
            });
        }
        let post = self.post.as_mut().expect("made above");
        if post.size == (w, h) && post.hdr.is_some() {
            return Ok(());
        }
        for t in [post.hdr.take(), post.bytes.take()].into_iter().flatten() {
            Self::drop_target(gl, t);
        }
        for [a, b] in post.levels.drain(..) {
            Self::drop_target(gl, a);
            Self::drop_target(gl, b);
        }
        post.size = (w, h);
        post.hdr = Some(Self::target(gl, w as i32, h as i32, false)?);
        let (mut lw, mut lh) = (w as i32, h as i32);
        for _ in 0..m3::BLOOM_LEVELS {
            lw = (lw + 1) / 2;
            lh = (lh + 1) / 2;
            post.levels.push([
                Self::target(gl, lw, lh, true)?,
                Self::target(gl, lw, lh, true)?,
            ]);
        }
        Ok(())
    }

    /// The programs and pictures of SPEC appendix I for a `w` x `h`
    /// window, made the first time and when the window changes; after
    /// [`Gl3d::ensure_post`].
    unsafe fn ensure_shading(&mut self, gl: &dyn gles::Gl, w: u32, h: u32) -> Result<(), GlError> {
        let header = self.header.clone();
        let post = self.post.as_mut().expect("made before");
        if post.shade.is_none() {
            let shared = |src: &str| format!("{IMAGE_ROWS}{SURFACE}{src}");
            let depths_program = compile(
                gl,
                &header,
                &format!("{BEND}{INSTANCE}{WIND}{DEPTHS_VERTEX}"),
                &format!("{HOLES}{DEPTHS_FRAGMENT}"),
                &ATTRIBUTES,
            )?;
            let occlusion = compile(gl, &header, POST_VERTEX, &shared(OCCLUSION), &[])?;
            let smooth = compile(gl, &header, POST_VERTEX, &shared(SMOOTH), &[])?;
            let shafts = compile(gl, &header, POST_VERTEX, &shared(SHAFTS), &[])?;
            let edges = compile(gl, &header, POST_VERTEX, &shared(EDGES), &[])?;
            let widen = compile(
                gl,
                &header,
                POST_VERTEX,
                &format!("{IMAGE_ROWS}{WIDEN}"),
                &[],
            )?;
            let ink_program =
                compile(gl, &header, POST_VERTEX, &format!("{IMAGE_ROWS}{INK}"), &[])?;
            let sharpen = compile(
                gl,
                &header,
                POST_VERTEX,
                &format!("{IMAGE_ROWS}{SHARPEN}"),
                &[],
            )?;
            let focused = |src: &str| format!("{IMAGE_ROWS}{SURFACE}{FOCUS_COMMON}{src}");
            let focus_first = compile(gl, &header, POST_VERTEX, &focused(FOCUS_FIRST), &[])?;
            let focus_down = compile(gl, &header, POST_VERTEX, &focused(FOCUS_DOWN), &[])?;
            let focus_blur = compile(gl, &header, POST_VERTEX, &focused(FOCUS_BLUR), &[])?;
            let focus_apply = compile(gl, &header, POST_VERTEX, &focused(FOCUS_APPLY), &[])?;
            post.shade = Some(Shading {
                depths_program,
                occlusion,
                smooth,
                shafts,
                sharpen,
                edges,
                widen,
                ink_program,
                focus_first,
                focus_down,
                focus_blur,
                focus_apply,
                size: (0, 0),
                depths: None,
                raw: None,
                ao: None,
                rays: None,
                graded: None,
                ink: None,
                soft: Vec::new(),
                focused: None,
            });
        }
        let sh = post.shade.as_mut().expect("made above");
        if sh.size == (w, h) && sh.depths.is_some() {
            return Ok(());
        }
        Self::drop_shading_pictures(gl, sh);
        let (wi, hi) = (w as i32, h as i32);
        // The pass's depth and normal in full floats, with a depth buffer.
        let depths = Self::target(gl, wi, hi, true)?;
        let rb = gl.create_renderbuffer().map_err(GlError::Draw)?;
        gl.bind_renderbuffer(gles::RENDERBUFFER, Some(rb));
        gl.renderbuffer_storage(gles::RENDERBUFFER, gles::DEPTH_COMPONENT24, wi, hi);
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(depths.fbo));
        gl.framebuffer_renderbuffer(
            gles::FRAMEBUFFER,
            gles::DEPTH_ATTACHMENT,
            gles::RENDERBUFFER,
            Some(rb),
        );
        let status = gl.check_framebuffer_status(gles::FRAMEBUFFER);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        gl.bind_renderbuffer(gles::RENDERBUFFER, None);
        sh.depths = Some((depths, rb));
        if status != gles::FRAMEBUFFER_COMPLETE {
            return Err(GlError::Unsupported("a framebuffer of floats with depth"));
        }
        let one = |gl: &dyn gles::Gl| {
            Self::target_of(gl, wi, hi, gles::R16F, gles::RED, gles::HALF_FLOAT)
        };
        sh.raw = Some(one(gl)?);
        sh.ao = Some(one(gl)?);
        sh.rays = Some(one(gl)?);
        // In full floats: 1 over a depth, compared with the layer's own.
        let near =
            |gl: &dyn gles::Gl| Self::target_of(gl, wi, hi, gles::R32F, gles::RED, gles::FLOAT);
        sh.ink = Some([near(gl)?, near(gl)?]);
        sh.graded = Some(Self::target(gl, wi, hi, false)?);
        let (mut lw, mut lh) = (wi, hi);
        for _ in 0..m3::FOCUS_SIZES.1 {
            lw = (lw + 1) / 2;
            lh = (lh + 1) / 2;
            sh.soft.push([
                Self::target(gl, lw, lh, true)?,
                Self::target(gl, lw, lh, true)?,
            ]);
        }
        sh.focused = Some(Self::target(gl, wi, hi, true)?);
        sh.size = (w, h);
        Ok(())
    }

    unsafe fn drop_shading_pictures(gl: &dyn gles::Gl, sh: &mut Shading) {
        if let Some((t, rb)) = sh.depths.take() {
            Self::drop_target(gl, t);
            gl.delete_renderbuffer(rb);
        }
        let [first, second] = sh
            .ink
            .take()
            .map_or([None, None], |[a, b]| [Some(a), Some(b)]);
        for [a, b] in sh.soft.drain(..) {
            Self::drop_target(gl, a);
            Self::drop_target(gl, b);
        }
        for t in [
            sh.raw.take(),
            sh.ao.take(),
            sh.rays.take(),
            sh.graded.take(),
            sh.focused.take(),
            first,
            second,
        ]
        .into_iter()
        .flatten()
        {
            Self::drop_target(gl, t);
        }
        sh.size = (0, 0);
    }

    /// SPEC-I.3.1 to SPEC-I.3.3 and SPEC-I.3.7: the pass before the layer,
    /// then the shadow in corners and the shafts it gives, and in ABI 1.9 a
    /// TOON's lines (SPEC-L.7.3). Whether each was made: (corners, shafts,
    /// lines).
    #[allow(clippy::too_many_arguments)]
    unsafe fn shade_passes(
        &mut self,
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
        scale: f32,
        layer: &Layer,
        drawn: &[scene3d::Drawn],
        buffers: &[Draw],
        rows: &[i32],
        cuts: &[Option<(gles::Texture, scene3d::Holes)>],
        lots: &[Lot],
        instances: Option<gles::Buffer>,
        shade: &vy_dl::Shade,
        toon: Option<&vy_dl::Toon>,
    ) -> Result<(bool, bool, bool), GlError> {
        self.ensure_post(gl, w, h)?;
        self.ensure_shading(gl, w, h)?;
        let sc = layer.scene;
        let post = self.post.as_ref().expect("made above");
        let sh = post.shade.as_ref().expect("made above");
        let (depths, _) = sh.depths.as_ref().expect("made above");
        // SPEC-I.3.1: the pass, one sample at each pixel's centre.
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(depths.fbo));
        gl.viewport(0, 0, w as i32, h as i32);
        gl.disable(gles::BLEND);
        gl.enable(gles::DEPTH_TEST);
        gl.depth_func(gles::LESS);
        gl.depth_mask(true);
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.clear_depth_f32(1.0);
        gl.clear(gles::COLOR_BUFFER_BIT | gles::DEPTH_BUFFER_BIT);
        let p = sh.depths_program;
        gl.use_program(Some(p));
        let at = |name: &str| gl.get_uniform_location(p, name);
        gl.uniform_matrix_4_f32_slice(at("u_view").as_ref(), false, &mat4(&sc.view));
        gl.uniform_matrix_4_f32_slice(at("u_proj").as_ref(), false, &projection(sc, w, h, scale));
        let (model_at, normal_at) = (at("u_model"), at("u_normal"));
        // SPEC-L.3.1: a BEND bent here too.
        let bend_at = at("u_bend");
        gl.active_texture(gles::TEXTURE0 + JOINTS_UNIT as u32);
        gl.bind_texture(gles::TEXTURE_2D, self.joints.map(|(t, _)| t));
        gl.uniform_1_i32(at("u_joints").as_ref(), JOINTS_UNIT);
        gl.active_texture(gles::TEXTURE0);
        // SPEC-L.21.2: a CUT's holes in the pass. Nothing on unit 0 until
        // a CUT binds its image: the pass's own texture, which it draws
        // into, may lie there from the frame before, and WebGL 2 refuses a
        // draw that could read what it writes (INVALID_OPERATION).
        let cut_at = holes_at(gl, p);
        gl.uniform_1_i32(at("u_tex").as_ref(), 0);
        gl.bind_texture(gles::TEXTURE_2D, None);
        let instanced_at = at("u_instanced");
        let wind_at = at("u_wind");
        let unlined_at = at("u_unlined");
        for ((((d, draw), &row), cut), &lot) in
            drawn.iter().zip(buffers).zip(rows).zip(cuts).zip(lots)
        {
            if d.blend.is_some() || i32::from(d.mesh.flags) & m3::UNLIT != 0 || lot == Lot::Rest {
                continue;
            }
            gl.uniform_1_i32(instanced_at.as_ref(), i32::from(lot != Lot::One));
            gl.uniform_1_i32(unlined_at.as_ref(), i32::from(d.unlined()));
            set_wind(gl, wind_at.as_ref(), layer.wind_for(d));
            set_holes(gl, &cut_at, cut.as_ref().map(|(_, holes)| holes));
            if let Some((t, _)) = cut {
                gl.bind_texture(gles::TEXTURE_2D, Some(*t));
            }
            gl.uniform_1_i32(bend_at.as_ref(), row);
            gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &mat4(&d.mesh.matrix));
            gl.uniform_matrix_3_f32_slice(normal_at.as_ref(), false, &normal_cols(&d.mesh.matrix));
            match (lot, instances) {
                (Lot::Lead(n, base), Some(vbo)) => issue_instanced(gl, draw, n, base, vbo),
                _ => draw.issue(gl),
            }
        }
        gl.bind_vertex_array(None);
        gl.disable(gles::DEPTH_TEST);
        gl.bind_vertex_array(Some(post.vao));
        let screen = |p: gles::Program, into: &Target| {
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(into.fbo));
            gl.viewport(0, 0, into.w, into.h);
            gl.use_program(Some(p));
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_2_i32(at("u_size").as_ref(), into.w, into.h);
            gl.uniform_1_f32(at("u_scale").as_ref(), scale);
            gl.uniform_1_f32(at("u_focal").as_ref(), sc.focal);
            gl.uniform_2_f32(at("u_centre").as_ref(), sc.centre[0], sc.centre[1]);
            gl.active_texture(gles::TEXTURE0);
            gl.bind_texture(gles::TEXTURE_2D, Some(depths.tex));
            gl.uniform_1_i32(at("u_depths").as_ref(), 0);
        };
        let corners = shade.ao_strength > 0.0;
        if corners {
            let (raw, ao) = (
                sh.raw.as_ref().expect("made"),
                sh.ao.as_ref().expect("made"),
            );
            let p = sh.occlusion;
            screen(p, raw);
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_1_f32(at("u_near").as_ref(), sc.near);
            gl.uniform_1_f32(at("u_radius").as_ref(), shade.ao_radius);
            gl.uniform_1_f32(at("u_strength").as_ref(), shade.ao_strength);
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
            let p = sh.smooth;
            screen(p, ao);
            gl.active_texture(gles::TEXTURE1);
            gl.bind_texture(gles::TEXTURE_2D, Some(raw.tex));
            gl.uniform_1_i32(gl.get_uniform_location(p, "u_raw").as_ref(), 1);
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
        }
        // SPEC-I.3.7: the shafts, when the sun is in front of the eye.
        let l = scene3d::sun_in_eye(sc);
        let rays = shade.shafts > 0.0 && l[2] > 0.0;
        if rays {
            let p = sh.shafts;
            screen(p, sh.rays.as_ref().expect("made"));
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_3_f32(at("u_l").as_ref(), l[0], l[1], l[2]);
            gl.uniform_2_f32(
                at("u_q").as_ref(),
                scale * (sc.centre[0] + sc.focal * l[0] / l[2]),
                scale * (sc.centre[1] - sc.focal * l[1] / l[2]),
            );
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
        }
        // SPEC-L.7.3: the edges, widened to W pixels along the rows and
        // then the columns.
        let toon = toon.filter(|t| t.ink > 0.0);
        if let Some(t) = toon {
            let [first, second] = sh.ink.as_ref().expect("made");
            let p = sh.edges;
            screen(p, first);
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_1_f32(at("u_edge").as_ref(), t.edge);
            gl.uniform_1_i32(at("u_creases").as_ref(), i32::from(t.crease > 0.0));
            gl.uniform_1_f32(at("u_cos").as_ref(), t.crease.to_radians().cos());
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
            let width = ((t.ink * scale + 0.5).floor() as i32).max(1);
            let p = sh.widen;
            for (from, into, step) in [(first, second, (1, 0)), (second, first, (0, 1))] {
                gl.bind_framebuffer(gles::FRAMEBUFFER, Some(into.fbo));
                gl.viewport(0, 0, into.w, into.h);
                gl.use_program(Some(p));
                let at = |name: &str| gl.get_uniform_location(p, name);
                gl.uniform_2_i32(at("u_size").as_ref(), into.w, into.h);
                gl.uniform_2_i32(at("u_step").as_ref(), step.0, step.1);
                gl.uniform_1_i32(at("u_a").as_ref(), (width - 1) / 2);
                gl.uniform_1_i32(at("u_b").as_ref(), width / 2);
                gl.active_texture(gles::TEXTURE0);
                gl.bind_texture(gles::TEXTURE_2D, Some(from.tex));
                gl.uniform_1_i32(at("u_src").as_ref(), 0);
                gl.draw_arrays(gles::TRIANGLES, 0, 3);
            }
        }
        gl.active_texture(gles::TEXTURE0);
        gl.bind_vertex_array(None);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        Ok((corners, rays, toon.is_some()))
    }

    /// SPEC-L.7.4: the lines of the pass before the layer into the frame
    /// that is bound: every sample of a pixel on one its colour, and the
    /// lesser of its depth and the line's.
    /// `shaft` is what the shafts' picture will be multiplied by, 0 without.
    unsafe fn lay_lines(
        &self,
        gl: &dyn gles::Gl,
        sc: &vy_dl::Scene,
        rgb: [f32; 3],
        exposure: f32,
        shaft: Option<[f32; 3]>,
    ) {
        let Some(post) = &self.post else { return };
        let Some(sh) = &post.shade else { return };
        let Some([on, _]) = &sh.ink else { return };
        let p = sh.ink_program;
        gl.use_program(Some(p));
        gl.bind_vertex_array(Some(post.vao));
        let at = |name: &str| gl.get_uniform_location(p, name);
        gl.active_texture(gles::TEXTURE0 + INK_UNIT);
        gl.bind_texture(gles::TEXTURE_2D, Some(on.tex));
        gl.uniform_1_i32(at("u_ink").as_ref(), INK_UNIT as i32);
        gl.active_texture(gles::TEXTURE0);
        gl.uniform_3_f32(at("u_ink_rgb").as_ref(), rgb[0], rgb[1], rgb[2]);
        gl.uniform_1_f32(at("u_exposure").as_ref(), exposure);
        let (rays, k) = match (shaft, &sh.rays) {
            (Some(k), Some(r)) => (r.tex, k),
            _ => (on.tex, [0.0; 3]),
        };
        gl.uniform_3_f32(at("u_shaft").as_ref(), k[0], k[1], k[2]);
        gl.active_texture(gles::TEXTURE0 + INK_UNIT + 1);
        gl.bind_texture(gles::TEXTURE_2D, Some(rays));
        gl.uniform_1_i32(at("u_shafts").as_ref(), INK_UNIT as i32 + 1);
        gl.active_texture(gles::TEXTURE0);
        let (n, f) = (sc.near, sc.far);
        gl.uniform_2_f32(
            at("u_depth").as_ref(),
            (f + n) / (f - n),
            -2.0 * f * n / (f - n),
        );
        gl.disable(gles::BLEND);
        // The colour whatever stands there, and then the depth where the
        // line is the nearer.
        gl.depth_mask(false);
        gl.depth_func(gles::ALWAYS);
        gl.draw_arrays(gles::TRIANGLES, 0, 3);
        gl.depth_mask(true);
        gl.depth_func(gles::LESS);
        gl.draw_arrays(gles::TRIANGLES, 0, 3);
    }

    /// SPEC-H.3.3 to SPEC-H.3.5: the multisampled frame in linear light
    /// resolved, its glow made, and the curve drawn into `target`.
    #[allow(clippy::too_many_arguments)]
    unsafe fn finish_linear(
        &mut self,
        gl: &dyn gles::Gl,
        msaa: gles::Framebuffer,
        target: gles::Framebuffer,
        w: u32,
        h: u32,
        look: &vy_dl::Look,
        shafts: Option<[f32; 3]>,
        grade: Option<&vy_dl::Grade>,
        focus: Option<(vy_dl::Focus, f32)>,
        toon: bool,
    ) -> Result<(), GlError> {
        self.ensure_post(gl, w, h)?;
        if toon {
            let post = self.post.as_mut().expect("made above");
            if post.bytes.is_none() {
                let (w, h) = (w as i32, h as i32);
                let (format, kind) = (gles::RGBA8, gles::UNSIGNED_BYTE);
                post.bytes = Some(Self::target_of(gl, w, h, format, gles::RGBA, kind)?);
            }
        }
        if grade.is_some() {
            self.ensure_shading(gl, w, h)?;
        }
        let post = self.post.as_ref().expect("made above");
        let hdr = post.hdr.as_ref().expect("made above");
        // The finished picture goes by the evened edges (SPEC-L.7.5).
        let bytes = post.bytes.as_ref().filter(|_| toon);
        let page = bytes.map_or(target, |b| b.fbo);
        // SPEC-I.3.7: the shafts' picture and what it is multiplied by, or
        // the frame itself and 0.
        let rays = post.shade.as_ref().and_then(|sh| sh.rays.as_ref());
        let (rays_tex, shaft) = match (shafts, rays) {
            (Some(k), Some(r)) => (r.tex, k),
            _ => (hdr.tex, [0.0; 3]),
        };
        // The samples' mean: GL's resolve of the half floats.
        gl.bind_framebuffer(gles::READ_FRAMEBUFFER, Some(msaa));
        gl.bind_framebuffer(gles::DRAW_FRAMEBUFFER, Some(hdr.fbo));
        gl.blit_framebuffer(
            0,
            0,
            w as i32,
            h as i32,
            0,
            0,
            w as i32,
            h as i32,
            gles::COLOR_BUFFER_BIT,
            gles::NEAREST,
        );
        gl.disable(gles::BLEND);
        gl.disable(gles::DEPTH_TEST);
        gl.bind_vertex_array(Some(post.vao));
        gl.active_texture(gles::TEXTURE0);
        let pass = |program: gles::Program, into: &Target| {
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(into.fbo));
            gl.viewport(0, 0, into.w, into.h);
            gl.use_program(Some(program));
            let at = |name: &str| gl.get_uniform_location(program, name);
            gl.uniform_2_i32(at("u_size").as_ref(), into.w, into.h);
            gl.uniform_1_i32(at("u_src").as_ref(), 0);
        };
        // ABI 1.9: a FOCUS's soft part, and the pixels moved towards it
        // with the shafts and the lines in them (SPEC-L.9.2, SPEC-L.9.3);
        // the glow and the curve read those as they are (SPEC-L.9.4).
        let shading = post.shade.as_ref();
        let focused = match (focus, shading) {
            (Some((f, far)), Some(sh)) if f.blur > 0.0 && sh.focused.is_some() => {
                let depths = &sh.depths.as_ref().expect("made with the shading").0;
                let into_focused = sh.focused.as_ref().expect("checked above");
                let n = usize::from(f.size).clamp(1, sh.soft.len());
                let setup = |p: gles::Program, into: &Target, level: Option<gles::Texture>| {
                    pass(p, into);
                    let at = |name: &str| gl.get_uniform_location(p, name);
                    gl.uniform_1_f32(at("u_exposure").as_ref(), look.exposure);
                    gl.uniform_3_f32(at("u_shaft").as_ref(), shaft[0], shaft[1], shaft[2]);
                    gl.uniform_4_f32(at("u_focus").as_ref(), f.distance, f.sharp, f.range, f.blur);
                    gl.uniform_1_f32(at("u_far").as_ref(), far);
                    gl.active_texture(gles::TEXTURE0 + 5);
                    gl.bind_texture(gles::TEXTURE_2D, Some(depths.tex));
                    gl.uniform_1_i32(at("u_depths").as_ref(), 5);
                    gl.active_texture(gles::TEXTURE6);
                    gl.bind_texture(gles::TEXTURE_2D, Some(rays_tex));
                    gl.uniform_1_i32(at("u_shafts").as_ref(), 6);
                    gl.active_texture(gles::TEXTURE1);
                    gl.bind_texture(gles::TEXTURE_2D, level);
                    gl.uniform_1_i32(at("u_level").as_ref(), 1);
                    gl.active_texture(gles::TEXTURE0);
                    gl.bind_texture(gles::TEXTURE_2D, Some(hdr.tex));
                };
                // The sizes, each half the one before ...
                setup(sh.focus_first, &sh.soft[0][0], None);
                gl.draw_arrays(gles::TRIANGLES, 0, 3);
                for k in 1..n {
                    setup(sh.focus_down, &sh.soft[k][0], Some(sh.soft[k - 1][0].tex));
                    gl.draw_arrays(gles::TRIANGLES, 0, 3);
                }
                // ... the last blurred along the rows into its second
                // texture and along the columns back ...
                let [down, across] = &sh.soft[n - 1];
                for (from, into, step) in [(down, across, (1, 0)), (across, down, (0, 1))] {
                    setup(sh.focus_blur, into, Some(from.tex));
                    let at = |name: &str| gl.get_uniform_location(sh.focus_blur, name);
                    gl.uniform_2_i32(at("u_step").as_ref(), step.0, step.1);
                    gl.draw_arrays(gles::TRIANGLES, 0, 3);
                }
                // ... and read bilinearly at each pixel.
                setup(sh.focus_apply, into_focused, Some(down.tex));
                let at = |name: &str| gl.get_uniform_location(sh.focus_apply, name);
                gl.uniform_1_f32(at("u_div").as_ref(), (1u32 << n) as f32);
                gl.draw_arrays(gles::TRIANGLES, 0, 3);
                Some(into_focused.tex)
            }
            _ => None,
        };
        // What the glow and the curve read: the frame times the exposure
        // with the shafts, or the moved pixels as they are.
        let (from, exposure, shaft) = match focused {
            Some(tex) => (tex, 1.0, [0.0; 3]),
            None => (hdr.tex, look.exposure, shaft),
        };
        if look.bloom > 0.0 {
            // The sizes, each half the one before (SPEC-H.3.4) ...
            let mut src = from;
            for (k, [down, _]) in post.levels.iter().enumerate() {
                let p = post.down;
                pass(p, down);
                let at = |name: &str| gl.get_uniform_location(p, name);
                gl.uniform_1_i32(at("u_first").as_ref(), i32::from(k == 0));
                gl.uniform_1_f32(at("u_exposure").as_ref(), exposure);
                gl.uniform_1_f32(at("u_from").as_ref(), look.bloom_from);
                gl.uniform_3_f32(at("u_shaft").as_ref(), shaft[0], shaft[1], shaft[2]);
                gl.active_texture(gles::TEXTURE6);
                gl.bind_texture(gles::TEXTURE_2D, Some(rays_tex));
                gl.uniform_1_i32(at("u_shafts").as_ref(), 6);
                gl.active_texture(gles::TEXTURE0);
                gl.bind_texture(gles::TEXTURE_2D, Some(src));
                gl.draw_arrays(gles::TRIANGLES, 0, 3);
                src = down.tex;
            }
            // ... then each blurred: along the rows into its second
            // texture, and along the columns back into its first.
            let b = post.blur;
            for [down, across] in &post.levels {
                for (from, into, step) in [(down, across, (1, 0)), (across, down, (0, 1))] {
                    pass(b, into);
                    gl.uniform_2_i32(
                        gl.get_uniform_location(b, "u_step").as_ref(),
                        step.0,
                        step.1,
                    );
                    gl.bind_texture(gles::TEXTURE_2D, Some(from.tex));
                    gl.draw_arrays(gles::TRIANGLES, 0, 3);
                }
            }
        }
        let p = post.composite;
        // With a GRADE the finished picture is sharpened after (SPEC-I.3.8).
        let graded = grade.and_then(|_| post.shade.as_ref().and_then(|sh| sh.graded.as_ref()));
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(graded.map_or(page, |g| g.fbo)));
        gl.viewport(0, 0, w as i32, h as i32);
        gl.use_program(Some(p));
        let at = |name: &str| gl.get_uniform_location(p, name);
        gl.uniform_2_i32(at("u_size").as_ref(), w as i32, h as i32);
        gl.uniform_1_f32(at("u_exposure").as_ref(), exposure);
        gl.uniform_1_f32(at("u_bloom").as_ref(), look.bloom);
        gl.uniform_3_f32(at("u_shaft").as_ref(), shaft[0], shaft[1], shaft[2]);
        gl.active_texture(gles::TEXTURE6);
        gl.bind_texture(gles::TEXTURE_2D, Some(rays_tex));
        gl.uniform_1_i32(at("u_shafts").as_ref(), 6);
        let g = grade.copied().unwrap_or(vy_dl::Grade {
            saturation: 1.0,
            contrast: 1.0,
            warmth: 0.0,
            vignette: 0.0,
            sharpen: 0.0,
        });
        gl.uniform_1_i32(at("u_grade").as_ref(), i32::from(graded.is_some()));
        gl.uniform_1_f32(at("u_saturation").as_ref(), g.saturation);
        gl.uniform_1_f32(at("u_contrast").as_ref(), g.contrast);
        gl.uniform_1_f32(at("u_warmth").as_ref(), g.warmth);
        gl.uniform_1_f32(at("u_vignette").as_ref(), g.vignette);
        gl.active_texture(gles::TEXTURE0);
        gl.bind_texture(gles::TEXTURE_2D, Some(from));
        gl.uniform_1_i32(at("u_hdr").as_ref(), 0);
        for (k, [down, _]) in post.levels.iter().enumerate() {
            gl.active_texture(gles::TEXTURE1 + k as u32);
            gl.bind_texture(gles::TEXTURE_2D, Some(down.tex));
            gl.uniform_1_i32(at(&format!("u_level[{k}]")).as_ref(), 1 + k as i32);
        }
        gl.draw_arrays(gles::TRIANGLES, 0, 3);
        if let (Some(src), Some(sh)) = (graded, post.shade.as_ref()) {
            // SPEC-I.3.8: sharpened, held to 0-1, into the page.
            let p = sh.sharpen;
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(page));
            gl.viewport(0, 0, w as i32, h as i32);
            gl.use_program(Some(p));
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_2_i32(at("u_size").as_ref(), w as i32, h as i32);
            gl.uniform_1_f32(at("u_sharpen").as_ref(), g.sharpen);
            gl.active_texture(gles::TEXTURE0);
            gl.bind_texture(gles::TEXTURE_2D, Some(src.tex));
            gl.uniform_1_i32(at("u_src").as_ref(), 0);
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
        }
        if let Some(b) = bytes {
            let p = post.even;
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(target));
            gl.viewport(0, 0, w as i32, h as i32);
            gl.use_program(Some(p));
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_2_i32(at("u_size").as_ref(), w as i32, h as i32);
            gl.active_texture(gles::TEXTURE0);
            gl.bind_texture(gles::TEXTURE_2D, Some(b.tex));
            gl.uniform_1_i32(at("u_src").as_ref(), 0);
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
        }
        gl.active_texture(gles::TEXTURE0);
        gl.bind_vertex_array(None);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        Ok(())
    }

    /// A shadow map of `SIDE` x `SIDE` depths with its framebuffer
    /// (SPEC-D.7.5, SPEC-L.25.1).
    unsafe fn new_shadow_map(
        gl: &dyn gles::Gl,
    ) -> Result<(gles::Texture, gles::Framebuffer), GlError> {
        let shadow_map = gl.create_texture().map_err(GlError::Setup)?;
        gl.bind_texture(gles::TEXTURE_2D, Some(shadow_map));
        gl.tex_image_2d(
            gles::TEXTURE_2D,
            0,
            gles::DEPTH_COMPONENT32F as i32,
            SIDE,
            SIDE,
            0,
            gles::DEPTH_COMPONENT,
            gles::FLOAT,
            gles::PixelUnpackData::Slice(None),
        );
        for (k, v) in [
            // Compared where it is read, and the comparisons blended.
            (gles::TEXTURE_MIN_FILTER, gles::LINEAR),
            (gles::TEXTURE_MAG_FILTER, gles::LINEAR),
            (gles::TEXTURE_COMPARE_MODE, gles::COMPARE_REF_TO_TEXTURE),
            (gles::TEXTURE_COMPARE_FUNC, gles::LEQUAL),
            (gles::TEXTURE_WRAP_S, gles::CLAMP_TO_EDGE),
            (gles::TEXTURE_WRAP_T, gles::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(gles::TEXTURE_2D, k, v as i32);
        }
        // Not left where it was made: a mesh with no image binds nothing, and
        // WebGL 2 refuses a draw whose ordinary sampler has a texture that
        // compares on its unit, used or not (INVALID_OPERATION), where
        // desktop GL draws.
        gl.bind_texture(gles::TEXTURE_2D, None);
        let shadow_fbo = gl.create_framebuffer().map_err(GlError::Setup)?;
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(shadow_fbo));
        gl.framebuffer_texture_2d(
            gles::FRAMEBUFFER,
            gles::DEPTH_ATTACHMENT,
            gles::TEXTURE_2D,
            Some(shadow_map),
            0,
        );
        gl.draw_buffers(&[gles::NONE]);
        gl.read_buffer(gles::NONE);
        let status = gl.check_framebuffer_status(gles::FRAMEBUFFER);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        if status != gles::FRAMEBUFFER_COMPLETE {
            return Err(GlError::Setup(format!(
                "the shadow map's framebuffer 0x{status:04X}"
            )));
        }
        Ok((shadow_map, shadow_fbo))
    }

    unsafe fn ensure_msaa(
        &mut self,
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
        hdr: bool,
    ) -> Result<gles::Framebuffer, GlError> {
        if let Some(m) = self
            .msaa
            .as_ref()
            .filter(|m| (m.w, m.h, m.hdr) == (w, h, hdr))
        {
            return Ok(m.fbo);
        }
        if let Some(m) = self.msaa.take() {
            gl.delete_framebuffer(m.fbo);
            for b in m.buffers {
                gl.delete_renderbuffer(b);
            }
        }
        let (m, status) = Self::new_msaa(gl, w, h, hdr)?;
        let fbo = m.fbo;
        self.msaa = Some(m);
        if status != gles::FRAMEBUFFER_COMPLETE {
            if hdr {
                // A context that cannot draw half floats draws the layers
                // without a LOOK; the CPU draws those with one.
                return Err(GlError::Unsupported("a multisampled frame of half floats"));
            }
            return Err(GlError::Setup(format!(
                "no 4 x multisampled framebuffer: 0x{status:04X}"
            )));
        }
        Ok(fbo)
    }

    /// A MIRROR's frame and the texture it is resolved into, `w` x `h`,
    /// in half floats (SPEC-L.23.1): the frame's framebuffer and the
    /// texture's.
    unsafe fn ensure_mirror(
        &mut self,
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
    ) -> Result<(gles::Framebuffer, gles::Framebuffer, gles::Texture), GlError> {
        if let Some((m, t)) = self.mirror.as_ref().filter(|(m, _)| (m.w, m.h) == (w, h)) {
            return Ok((m.fbo, t.fbo, t.tex));
        }
        if let Some((m, t)) = self.mirror.take() {
            gl.delete_framebuffer(m.fbo);
            for b in m.buffers {
                gl.delete_renderbuffer(b);
            }
            Self::drop_target(gl, t);
        }
        let (m, status) = Self::new_msaa(gl, w, h, true)?;
        if status != gles::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(m.fbo);
            for b in m.buffers {
                gl.delete_renderbuffer(b);
            }
            return Err(GlError::Unsupported("a multisampled frame of half floats"));
        }
        let t = Self::target(gl, w as i32, h as i32, false)?;
        let out = (m.fbo, t.fbo, t.tex);
        self.mirror = Some((m, t));
        Ok(out)
    }

    /// A 4 x multisampled frame of `w` x `h`, of half floats when `hdr`,
    /// with its depth, and what GL says of its framebuffer.
    unsafe fn new_msaa(
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
        hdr: bool,
    ) -> Result<(Msaa, u32), GlError> {
        let color = gl.create_renderbuffer().map_err(GlError::Setup)?;
        gl.bind_renderbuffer(gles::RENDERBUFFER, Some(color));
        let format = if hdr { gles::RGBA16F } else { gles::RGBA8 };
        gl.renderbuffer_storage_multisample(gles::RENDERBUFFER, 4, format, w as i32, h as i32);
        let depth = gl.create_renderbuffer().map_err(GlError::Setup)?;
        gl.bind_renderbuffer(gles::RENDERBUFFER, Some(depth));
        gl.renderbuffer_storage_multisample(
            gles::RENDERBUFFER,
            4,
            gles::DEPTH_COMPONENT24,
            w as i32,
            h as i32,
        );
        let fbo = gl.create_framebuffer().map_err(GlError::Setup)?;
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_renderbuffer(
            gles::FRAMEBUFFER,
            gles::COLOR_ATTACHMENT0,
            gles::RENDERBUFFER,
            Some(color),
        );
        gl.framebuffer_renderbuffer(
            gles::FRAMEBUFFER,
            gles::DEPTH_ATTACHMENT,
            gles::RENDERBUFFER,
            Some(depth),
        );
        let status = gl.check_framebuffer_status(gles::FRAMEBUFFER);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        gl.bind_renderbuffer(gles::RENDERBUFFER, None);
        Ok((
            Msaa {
                fbo,
                buffers: [color, depth],
                w,
                h,
                hdr,
            },
            status,
        ))
    }

    /// The buffers of model `id` of `images`, made the first time it is
    /// drawn.
    unsafe fn model(
        &mut self,
        gl: &dyn gles::Gl,
        cache: u64,
        id: u32,
        model: &crate::Model,
    ) -> Result<(gles::VertexArray, i32), GlError> {
        let frame = self.frame;
        if let Some(g) = self.models.get_mut(&(cache, id)) {
            g.used = frame;
            return Ok((g.vao, g.count));
        }
        // A model with a skin too: its joints and weights go in a buffer
        // of their own below.
        let bytes = model.plain_bytes();
        let n = model.positions.len();
        let header = m3::MODEL_HEADER_BYTES as usize;
        let vertex = m3::VERTEX_BYTES as usize;
        let vao = gl.create_vertex_array().map_err(GlError::Draw)?;
        gl.bind_vertex_array(Some(vao));
        let vbo = gl.create_buffer().map_err(GlError::Draw)?;
        gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(
            gles::ARRAY_BUFFER,
            &bytes[header..header + vertex * n],
            gles::STATIC_DRAW,
        );
        let ibo = gl.create_buffer().map_err(GlError::Draw)?;
        gl.bind_buffer(gles::ELEMENT_ARRAY_BUFFER, Some(ibo));
        gl.buffer_data_u8_slice(
            gles::ELEMENT_ARRAY_BUFFER,
            &bytes[header + vertex * n..],
            gles::STATIC_DRAW,
        );
        let stride = vertex as i32;
        for (i, (size, offset)) in [(3, 0), (3, 12), (2, 24)].into_iter().enumerate() {
            gl.enable_vertex_attrib_array(i as u32);
            gl.vertex_attrib_pointer_f32(i as u32, size, gles::FLOAT, false, stride, offset);
        }
        // The colour: three bytes over 255 (SPEC-D.5.1).
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 3, gles::UNSIGNED_BYTE, true, stride, 32);
        let mut buffers = vec![vbo, ibo];
        // A skin's joints as floats and weights over 255 (SPEC-L.2.1).
        if let Some(skin) = &model.skin {
            let bytes: Vec<u8> = skin
                .of
                .iter()
                .zip(&skin.weights)
                .flat_map(|(a, b)| a.iter().chain(b).copied())
                .collect();
            let sbo = gl.create_buffer().map_err(GlError::Draw)?;
            gl.bind_buffer(gles::ARRAY_BUFFER, Some(sbo));
            gl.buffer_data_u8_slice(gles::ARRAY_BUFFER, &bytes, gles::STATIC_DRAW);
            gl.enable_vertex_attrib_array(4);
            gl.vertex_attrib_pointer_f32(4, 4, gles::UNSIGNED_BYTE, false, 8, 0);
            gl.enable_vertex_attrib_array(5);
            gl.vertex_attrib_pointer_f32(5, 4, gles::UNSIGNED_BYTE, true, 8, 4);
            buffers.push(sbo);
        }
        gl.bind_vertex_array(None);
        let count = model.indices.len() as i32;
        self.models.insert(
            (cache, id),
            GpuModel {
                vao,
                buffers,
                count,
                used: frame,
            },
        );
        Ok((vao, count))
    }

    /// The vertices of `drawn`'s `SPARKS` and `TRAIL`, as the reference
    /// makes them (SPEC-L.5.1, SPEC-L.5.2), each triangle's three in order
    /// in one buffer for the frame, a model's 36 bytes a vertex with its
    /// alpha in the fourth colour byte (SPEC-L.5.3). Each made drawn is
    /// given its stretch, and everything else `None`.
    unsafe fn made(
        &mut self,
        gl: &dyn gles::Gl,
        drawn: &[scene3d::Drawn],
    ) -> Result<Vec<Option<Draw>>, GlError> {
        if drawn.iter().all(|d| d.made.is_none()) {
            return Ok(vec![None; drawn.len()]);
        }
        let (vao, vbo) = match self.made {
            Some(m) => m,
            None => {
                let vao = gl.create_vertex_array().map_err(GlError::Draw)?;
                let vbo = gl.create_buffer().map_err(GlError::Draw)?;
                gl.bind_vertex_array(Some(vao));
                gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
                let stride = m3::VERTEX_BYTES as i32;
                for (i, (size, offset)) in [(3, 0), (3, 12), (2, 24)].into_iter().enumerate() {
                    gl.enable_vertex_attrib_array(i as u32);
                    gl.vertex_attrib_pointer_f32(
                        i as u32,
                        size,
                        gles::FLOAT,
                        false,
                        stride,
                        offset,
                    );
                }
                gl.enable_vertex_attrib_array(3);
                gl.vertex_attrib_pointer_f32(3, 4, gles::UNSIGNED_BYTE, true, stride, 32);
                gl.bind_vertex_array(None);
                self.made = Some((vao, vbo));
                (vao, vbo)
            }
        };
        let mut bytes: Vec<u8> = Vec::new();
        let mut out = Vec::with_capacity(drawn.len());
        let mut first = 0i32;
        for d in drawn {
            if d.made.is_none() {
                out.push(None);
                continue;
            }
            let m = &d.model;
            for &i in &m.indices {
                let i = usize::from(i);
                for v in m.positions[i].iter().chain(&m.normals[i]).chain(&m.uvs[i]) {
                    bytes.extend_from_slice(&v.to_le_bytes());
                }
                bytes.extend_from_slice(&m.colors[i]);
                bytes.push(d.alphas[i]);
            }
            let count = m.indices.len() as i32;
            out.push(Some(Draw {
                vao,
                count,
                first: Some(first),
            }));
            first += count;
        }
        gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(gles::ARRAY_BUFFER, &bytes, gles::STREAM_DRAW);
        gl.bind_buffer(gles::ARRAY_BUFFER, None);
        Ok(out)
    }

    /// The joints of `drawn`'s `BEND` in a texture of 32-bit floats, bound
    /// to [`JOINTS_UNIT`], one after the other along the rows in their order
    /// and three texels a joint, the rows of its 3 x 4 matrix (SPEC-L.3.1).
    /// Each `BEND` is given the texel its first joint starts at, and
    /// everything else -1. The texture is made the first time, with a row
    /// of zeros when the frame has no `BEND`: the programs
    /// sample it, and no other texture may stand in, since the shadow map
    /// would be read where it is drawn (WebGL refuses such a loop).
    unsafe fn joints(
        &mut self,
        gl: &dyn gles::Gl,
        drawn: &[scene3d::Drawn],
    ) -> Result<Vec<i32>, GlError> {
        let mut rows = Vec::with_capacity(drawn.len());
        let mut data: Vec<f32> = Vec::new();
        for d in drawn {
            match d.joints {
                Some(joints) => {
                    // Its first texel, four floats each.
                    rows.push((data.len() / 4) as i32);
                    data.extend(joints.iter().flatten());
                }
                None => rows.push(-1),
            }
        }
        let row = 4 * JOINT_TEXELS as usize;
        let height = data.len().div_ceil(row) as i32;
        data.resize(height as usize * row, 0.0);
        if height == 0 && self.joints.is_some() {
            return Ok(rows);
        }
        if height == 0 {
            data.resize(4 * JOINT_TEXELS as usize, 0.0);
        }
        let height = height.max(1);
        let room = self.joints.map_or(0, |(_, r)| r);
        let tex = match self.joints {
            Some((t, _)) => t,
            None => gl.create_texture().map_err(GlError::Draw)?,
        };
        gl.active_texture(gles::TEXTURE0 + JOINTS_UNIT as u32);
        gl.bind_texture(gles::TEXTURE_2D, Some(tex));
        gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 4);
        gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        if height > room {
            // Room for twice the rows, at most the 256 the joints of a list
            // fill (SPEC-L.2.3).
            let rows_made = (2 * height).clamp(1, JOINT_ROWS);
            gl.tex_image_2d(
                gles::TEXTURE_2D,
                0,
                gles::RGBA32F as i32,
                JOINT_TEXELS,
                rows_made,
                0,
                gles::RGBA,
                gles::FLOAT,
                gles::PixelUnpackData::Slice(None),
            );
            for (k, v) in [
                (gles::TEXTURE_MIN_FILTER, gles::NEAREST),
                (gles::TEXTURE_MAG_FILTER, gles::NEAREST),
                (gles::TEXTURE_WRAP_S, gles::CLAMP_TO_EDGE),
                (gles::TEXTURE_WRAP_T, gles::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(gles::TEXTURE_2D, k, v as i32);
            }
            gl.tex_parameter_i32(gles::TEXTURE_2D, gles::TEXTURE_MAX_LEVEL, 0);
            self.joints = Some((tex, rows_made));
        }
        gl.tex_sub_image_2d(
            gles::TEXTURE_2D,
            0,
            0,
            0,
            JOINT_TEXELS,
            height,
            gles::RGBA,
            gles::FLOAT,
            gles::PixelUnpackData::Slice(Some(&bytes)),
        );
        gl.active_texture(gles::TEXTURE0);
        Ok(rows)
    }

    /// The texture of resource `id`, with the smaller sizes the reference
    /// makes and keeps with the image (SPEC-D.7.3).
    unsafe fn image(
        &mut self,
        gl: &dyn gles::Gl,
        images: &ImageCache,
        id: u16,
        srgb: bool,
    ) -> Result<gles::Texture, GlError> {
        let cache = images.id();
        let frame = self.frame;
        if let Some((t, used)) = self.images.get_mut(&(cache, id, srgb)) {
            *used = frame;
            return Ok(*t);
        }
        let Some(mips) = images.mips(id) else {
            return Err(GlError::Unsupported("an image that is not decoded"));
        };
        let t = gl.create_texture().map_err(GlError::Draw)?;
        gl.bind_texture(gles::TEXTURE_2D, Some(t));
        gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
        gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
        // Every size RGBA, as the image itself is kept: a texture's sizes
        // share one format. A `MESH` takes the colour, a `GLASS` the alpha
        // too (SPEC-H.3.2).
        for level in 0..mips.levels() {
            let side = mips.side(level);
            let rgba: Vec<u8>;
            let data = match level {
                0 => &mips.base.data[..],
                l => {
                    rgba = mips.mips.smaller[l - 1]
                        .1
                        .iter()
                        .flatten()
                        .copied()
                        .collect();
                    &rgba[..]
                }
            };
            gl.tex_image_2d(
                gles::TEXTURE_2D,
                level as i32,
                if srgb {
                    gles::SRGB8_ALPHA8
                } else {
                    gles::RGBA8
                } as i32,
                side as i32,
                side as i32,
                0,
                gles::RGBA,
                gles::UNSIGNED_BYTE,
                gles::PixelUnpackData::Slice(Some(data)),
            );
        }
        for (k, v) in [
            (gles::TEXTURE_MIN_FILTER, gles::LINEAR_MIPMAP_LINEAR),
            (gles::TEXTURE_MAG_FILTER, gles::LINEAR),
            (gles::TEXTURE_WRAP_S, gles::REPEAT),
            (gles::TEXTURE_WRAP_T, gles::REPEAT),
        ] {
            gl.tex_parameter_i32(gles::TEXTURE_2D, k, v as i32);
        }
        gl.tex_parameter_i32(
            gles::TEXTURE_2D,
            gles::TEXTURE_MAX_LEVEL,
            (mips.levels() - 1) as i32,
        );
        self.images.insert((cache, id, srgb), (t, frame));
        Ok(t)
    }

    /// Draws the first `meshes` meshes of `layer` into `target` (the
    /// page's framebuffer, `w` x `h` physical pixels at `scale`), the whole
    /// of it, before the list's 2D part.
    ///
    /// # Safety
    /// `gl` must be current on this thread, and `target` a framebuffer of
    /// that size.
    #[allow(clippy::too_many_arguments)]
    pub(crate) unsafe fn draw(
        &mut self,
        gl: &dyn gles::Gl,
        target: gles::Framebuffer,
        w: u32,
        h: u32,
        scale: f32,
        layer: &Layer,
        meshes: usize,
        images: &ImageCache,
    ) -> Result<(), GlError> {
        let cache = images.id();
        let sc = layer.scene;
        let drawn = &layer.meshes[..meshes.min(layer.meshes.len())];
        let linear = layer.look.is_some();
        let msaa = self.ensure_msaa(gl, w, h, linear)?;
        let sun = Sun::new(sc);
        let light = light(&sun);
        let shadows = drawn.iter().any(|d| d.casts()) && drawn.iter().any(|d| d.receives());
        gl.disable(gles::SCISSOR_TEST);
        gl.disable(gles::BLEND);
        gl.disable(gles::CULL_FACE);
        gl.enable(gles::DEPTH_TEST);
        gl.depth_func(gles::LESS);
        gl.depth_mask(true);
        // SPEC-L.5.3: the vertices of the frame's SPARKS and TRAIL, as the
        // reference makes them, in one buffer.
        let made = self.made(gl, drawn)?;
        let mut buffers = Vec::with_capacity(drawn.len());
        for (d, m) in drawn.iter().zip(made) {
            buffers.push(match (d.source, m) {
                (Some(source), _) => {
                    let (vao, count) = self.model(gl, cache, d.mesh.model, source)?;
                    Draw {
                        vao,
                        count,
                        first: None,
                    }
                }
                (None, Some(draw)) => draw,
                (None, None) => unreachable!("a drawn without a model is made"),
            });
        }
        // SPEC-L.3.1: the joints of the frame's BEND, one after the other.
        let rows = self.joints(gl, drawn)?;
        // A MANY's instances, one call a run (SPEC-L.17.1).
        let deep = depths(drawn, &sc.view, images);
        let (lots, data) = lots(drawn, &deep);
        if !data.is_empty() {
            let vbo = match self.instances {
                Some(b) => b,
                None => {
                    let b = gl.create_buffer().map_err(GlError::Draw)?;
                    self.instances = Some(b);
                    b
                }
            };
            gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
            let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
            gl.buffer_data_u8_slice(gles::ARRAY_BUFFER, &bytes, gles::STREAM_DRAW);
            gl.bind_buffer(gles::ARRAY_BUFFER, None);
        }
        let instances = self.instances;
        let joints_tex = self.joints.map(|(t, _)| t);
        let bind_joints = |p: gles::Program| {
            gl.active_texture(gles::TEXTURE0 + JOINTS_UNIT as u32);
            gl.bind_texture(gles::TEXTURE_2D, joints_tex);
            gl.uniform_1_i32(gl.get_uniform_location(p, "u_joints").as_ref(), JOINTS_UNIT);
            gl.active_texture(gles::TEXTURE0);
        };
        // SPEC-L.21: the image and the edge of each drawn's CUT, the
        // texture the layer's program reads too.
        let mut cuts = Vec::with_capacity(drawn.len());
        for d in drawn {
            cuts.push(match layer.cut_for(d) {
                Some((_, holes)) => Some((self.image(gl, images, d.mesh.image, linear)?, holes)),
                None => None,
            });
        }
        // SPEC-D.7.5: the sun's shadow map; and a FAR's, where the first
        // does not reach (SPEC-L.25.1).
        let far = layer.far.filter(|_| shadows).map(|f| {
            let fs = Sun::new(&scene3d::far_scene(sc, &f));
            (f, self::light(&fs))
        });
        if far.is_some() {
            self.far_used = self.frame;
        }
        let far_map = match far {
            Some(_) => Some(match self.far_map {
                Some(m) => m,
                None => {
                    let m = Self::new_shadow_map(gl)?;
                    self.far_map = Some(m);
                    m
                }
            }),
            None => None,
        };
        let mut maps = vec![(self.shadow_fbo, light)];
        if let (Some((_, fl)), Some((_, fbo))) = (far, far_map) {
            maps.push((fbo, fl));
        }
        for (map_fbo, map_light) in maps.into_iter().filter(|_| shadows) {
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(map_fbo));
            gl.viewport(0, 0, SIDE, SIDE);
            gl.clear_depth_f32(1.0);
            gl.clear(gles::DEPTH_BUFFER_BIT);
            // What is whole first, and then what a CUT has made holes in
            // (SPEC-L.21.2): which is drawn first is nothing to a map.
            for (p, holes) in [
                (self.shadow_program, false),
                (self.shadow_cut_program, true),
            ] {
                if !cuts.iter().any(|c| c.is_some() == holes) {
                    continue;
                }
                gl.use_program(Some(p));
                gl.uniform_matrix_4_f32_slice(
                    gl.get_uniform_location(p, "u_light").as_ref(),
                    false,
                    &map_light,
                );
                let model_at = gl.get_uniform_location(p, "u_model");
                let bend_at = gl.get_uniform_location(p, "u_bend");
                let cut_at = gl.get_uniform_location(p, "u_cut");
                gl.uniform_1_i32(gl.get_uniform_location(p, "u_tex").as_ref(), 0);
                gl.active_texture(gles::TEXTURE0);
                bind_joints(p);
                let instanced_at = gl.get_uniform_location(p, "u_instanced");
                let wind_at = gl.get_uniform_location(p, "u_wind");
                for ((((d, draw), &row), cut), &lot) in
                    drawn.iter().zip(&buffers).zip(&rows).zip(&cuts).zip(&lots)
                {
                    if !d.casts() || lot == Lot::Rest || cut.is_some() != holes {
                        continue;
                    }
                    gl.uniform_1_i32(instanced_at.as_ref(), i32::from(lot != Lot::One));
                    set_wind(gl, wind_at.as_ref(), layer.wind_for(d));
                    if let Some((t, holes)) = cut {
                        gl.uniform_1_f32(cut_at.as_ref(), holes.edges[0]);
                        gl.bind_texture(gles::TEXTURE_2D, Some(*t));
                    }
                    gl.uniform_1_i32(bend_at.as_ref(), row);
                    gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &mat4(&d.mesh.matrix));
                    match (lot, instances) {
                        (Lot::Lead(n, base), Some(vbo)) => issue_instanced(gl, draw, n, base, vbo),
                        _ => draw.issue(gl),
                    }
                }
            }
        }
        // ABI 1.6: the pass before the layer, the shadow in corners and the
        // shafts (SPEC-I.3.1 to SPEC-I.3.3, SPEC-I.3.7).
        // In ABI 1.9 a TOON with lines draws the pass too (SPEC-L.7.3).
        let shade = layer.shade.filter(|_| linear);
        let (corners, rays, lines) = if linear && layer.needs_depths() {
            let none = vy_dl::Shade {
                ao_radius: 0.0,
                ao_strength: 0.0,
                soft: 0,
                sharp: 1,
                shafts: 0.0,
            };
            let sh = shade.unwrap_or(none);
            let toon = layer.toon.filter(|_| layer.inks());
            self.shade_passes(
                gl,
                w,
                h,
                scale,
                layer,
                drawn,
                &buffers,
                &rows,
                &cuts,
                &lots,
                instances,
                &sh,
                toon.as_ref(),
            )?
        } else {
            (false, false, false)
        };
        // SPEC-I.3.7: what the shafts' picture is multiplied by.
        let shafts = |look: Option<vy_dl::Look>| {
            let sh = shade.filter(|_| rays)?;
            let e = look?.exposure;
            Some(sc.sun.map(|c| e * sh.shafts * c))
        };
        gl.enable(gles::DEPTH_TEST);
        gl.depth_func(gles::LESS);
        gl.depth_mask(true);
        // The frame, 4 x multisampled; with a MIRROR its image first, in a
        // frame of its own cleared to nothing (SPEC-L.23.1).
        let mirror_op = layer.mirror.filter(|_| linear);
        let mirror_frame = match mirror_op {
            Some(_) => {
                self.mirror_used = self.frame;
                Some(self.ensure_mirror(gl, w, h)?)
            }
            None => None,
        };
        for in_mirror in [true, false] {
            let (frame, mirror_view) = match (in_mirror, mirror_op, mirror_frame) {
                (true, Some(m), Some((f, _, _))) => {
                    (f, Some(scene3d::mirror_view(&sc.view, m.height)))
                }
                (true, _, _) => continue,
                (false, _, _) => (msaa, None),
            };
            let view = mirror_view.unwrap_or(sc.view);
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(frame));
            gl.viewport(0, 0, w as i32, h as i32);
            let clear = sc.clear.map(|c| c.clamp(0.0, 1.0));
            if in_mirror {
                gl.clear_color(0.0, 0.0, 0.0, 0.0);
            } else {
                gl.clear_color(clear[0], clear[1], clear[2], 1.0);
            }
            gl.clear_depth_f32(1.0);
            gl.clear(gles::COLOR_BUFFER_BIT | gles::DEPTH_BUFFER_BIT);
            let p = self.program;
            gl.use_program(Some(p));
            let at = |name: &str| gl.get_uniform_location(p, name);
            let v3 =
                |name: &str, v: [f32; 3]| gl.uniform_3_f32(at(name).as_ref(), v[0], v[1], v[2]);
            let f1 = |name: &str, v: f32| gl.uniform_1_f32(at(name).as_ref(), v);
            gl.uniform_matrix_4_f32_slice(at("u_view").as_ref(), false, &mat4(&view));
            gl.uniform_matrix_4_f32_slice(
                at("u_proj").as_ref(),
                false,
                &projection(sc, w, h, scale),
            );
            gl.uniform_matrix_4_f32_slice(at("u_light").as_ref(), false, &light);
            v3("u_sun_dir", scene3d::sun_direction(sc.sun_dir));
            v3("u_sun", sc.sun);
            v3("u_sky", sc.sky);
            v3("u_ground", sc.ground);
            v3("u_eye", scene3d::eye_in_world(&view));
            // SPEC-L.23.1: the mirror's pass keeps what stands above the plane;
            // SPEC-L.23.2: the picture's water reads its image.
            gl.uniform_1_i32(at("u_clip").as_ref(), i32::from(in_mirror));
            f1("u_clip_y", mirror_op.map_or(0.0, |m| m.height));
            let mirrored = mirror_frame.filter(|_| !in_mirror).map(|(_, _, t)| t);
            gl.uniform_1_i32(at("u_has_mirror").as_ref(), i32::from(mirrored.is_some()));
            f1("u_ripple", mirror_op.map_or(0.0, |m| m.ripple * scale));
            gl.uniform_2_i32(at("u_mirror_size").as_ref(), w as i32, h as i32);
            gl.uniform_1_i32(at("u_mirror").as_ref(), MIRROR_UNIT as i32);
            gl.active_texture(gles::TEXTURE0 + MIRROR_UNIT);
            gl.bind_texture(gles::TEXTURE_2D, mirrored);
            gl.active_texture(gles::TEXTURE0);
            v3("u_fog", sc.fog);
            f1("u_fog_start", sc.fog_start);
            f1("u_fog_full", sc.fog_full);
            f1("u_fog_most", sc.fog_most);
            // SPEC-L.13.1: the AIR of a layer in linear light.
            let air = layer.air.filter(|_| layer.look.is_some());
            f1("u_air_base", air.map_or(0.0, |a| a.base));
            f1("u_air_falloff", air.map_or(0.0, |a| a.falloff));
            // ABI 1.9: the tones of a TOON (SPEC-L.7.1, SPEC-L.7.2).
            let toon = layer.toon.filter(|_| linear);
            gl.uniform_1_i32(
                at("u_bands").as_ref(),
                toon.map_or(0, |t| i32::from(t.bands)),
            );
            f1("u_toon_soft", toon.map_or(0.0, |t| t.soft));
            v3("u_toon_shadow", toon.map_or([1.0; 3], |t| t.shadow));
            f1("u_toon_flat", toon.map_or(0.0, |t| t.flat));
            // SPEC-I.3.4: soft shadows move the point further along the normal.
            let soft = shade.map_or(0, |sh| i32::from(sh.soft));
            f1(
                "u_offset",
                if soft > 0 {
                    (1.4 + 1.4 * soft as f32) * sc.shadow_radius / SIDE as f32
                } else {
                    scene3d::shadow_offset(sc.shadow_radius)
                },
            );
            gl.uniform_1_i32(at("u_soft").as_ref(), soft);
            gl.uniform_1_i32(
                at("u_sharp").as_ref(),
                shade.map_or(1, |sh| i32::from(sh.sharp)),
            );
            f1("u_margin", scene3d::SHADOW_MARGIN);
            gl.uniform_1_i32(at("u_shadows").as_ref(), i32::from(shadows));
            // ABI 1.5: linear light, the haze and the point lights (SPEC
            // appendix H).
            gl.uniform_1_i32(at("u_linear").as_ref(), i32::from(linear));
            f1("u_haze", layer.look.map_or(0.0, |l| l.haze));
            let lights = &layer.lights[..layer.lights.len().min(m3::MAX_LIGHTS as usize)];
            gl.uniform_1_i32(at("u_lights").as_ref(), lights.len() as i32);
            if !lights.is_empty() {
                let flat = |f: &dyn Fn(&vy_dl::Light) -> [f32; 3]| -> Vec<f32> {
                    lights.iter().flat_map(f).collect()
                };
                gl.uniform_3_f32_slice(at("u_light_at[0]").as_ref(), &flat(&|l| l.at));
                gl.uniform_3_f32_slice(at("u_light_color[0]").as_ref(), &flat(&|l| l.color));
                let reach: Vec<f32> = lights.iter().map(|l| l.reach).collect();
                gl.uniform_1_f32_slice(at("u_light_reach[0]").as_ref(), &reach);
            }
            gl.active_texture(gles::TEXTURE1);
            gl.bind_texture(gles::TEXTURE_2D, Some(self.shadow_map));
            gl.uniform_1_i32(at("u_shadow").as_ref(), 1);
            // SPEC-L.25.2: a FAR's map, where the first does not reach.
            gl.uniform_1_i32(at("u_far").as_ref(), i32::from(far_map.is_some()));
            gl.uniform_1_i32(at("u_shadow_far").as_ref(), FAR_UNIT as i32);
            gl.active_texture(gles::TEXTURE0 + FAR_UNIT);
            gl.bind_texture(gles::TEXTURE_2D, far_map.map(|(t, _)| t));
            gl.active_texture(gles::TEXTURE0);
            if let Some((f, fl)) = far {
                gl.uniform_matrix_4_f32_slice(at("u_light_far").as_ref(), false, &fl);
                f1(
                    "u_offset_far",
                    if soft > 0 {
                        (1.4 + 1.4 * soft as f32) * f.radius / SIDE as f32
                    } else {
                        scene3d::shadow_offset(f.radius)
                    },
                );
            }
            gl.uniform_1_i32(at("u_tex").as_ref(), 0);
            // SPEC-I.3.3: the smoothed shadow in corners, read at the pixel.
            let ao_tex = self
                .post
                .as_ref()
                .and_then(|p| p.shade.as_ref())
                .and_then(|sh| sh.ao.as_ref())
                .filter(|_| corners && !in_mirror)
                .map(|t| t.tex);
            gl.uniform_1_i32(at("u_has_ao").as_ref(), i32::from(ao_tex.is_some()));
            gl.active_texture(gles::TEXTURE2);
            gl.bind_texture(gles::TEXTURE_2D, ao_tex);
            gl.uniform_1_i32(at("u_ao").as_ref(), 2);
            gl.active_texture(gles::TEXTURE0);
            let relief_at = at("u_relief");
            let (rim_at, rim_width_at) = (at("u_rim"), at("u_rim_width"));
            let sheer_at = at("u_sheer");
            let turned_at = at("u_turned");
            let cut_at = holes_at(gl, p);
            let (has_map_at, glow_at) = (at("u_has_map"), at("u_glow"));
            gl.uniform_1_i32(at("u_map").as_ref(), MAP_UNIT as i32);
            // SPEC-L.31: a CLOUDS's image, its bytes as numbers; nothing on
            // its unit without one.
            let clouds = match layer.clouds {
                Some(c) => Some((c, self.image(gl, images, c.image, false)?)),
                None => None,
            };
            gl.uniform_1_i32(at("u_has_clouds").as_ref(), i32::from(clouds.is_some()));
            gl.uniform_1_i32(at("u_clouds").as_ref(), CLOUDS_UNIT as i32);
            if let Some((c, _)) = clouds {
                gl.uniform_4_f32(at("u_cloud").as_ref(), c.scale, c.x, c.z, c.strength);
            }
            gl.active_texture(gles::TEXTURE0 + CLOUDS_UNIT);
            gl.bind_texture(gles::TEXTURE_2D, clouds.map(|(_, t)| t));
            gl.active_texture(gles::TEXTURE0);
            // Nothing on the map's unit until a MATTER binds its map: the 2D
            // path leaves its integer edge table there, and WebGL 2 refuses a
            // draw whose float sampler reads an integer texture, used or not
            // (INVALID_OPERATION), where desktop GL draws.
            gl.active_texture(gles::TEXTURE0 + MAP_UNIT);
            gl.bind_texture(gles::TEXTURE_2D, None);
            gl.active_texture(gles::TEXTURE0);
            let (water_at, water_colour_at) = (at("u_water"), at("u_water_colour"));
            let waves_at: [_; 4] = core::array::from_fn(|i| at(&format!("u_waves[{i}]")));
            let (model_at, normal_at) = (at("u_model"), at("u_normal"));
            let (tint_at, gloss_at) = (at("u_tint"), at("u_gloss"));
            let (unlit_at, receive_at, has_tex_at) =
                (at("u_unlit"), at("u_receive"), at("u_has_tex"));
            let (blend_at, opacity_at) = (at("u_blend"), at("u_opacity"));
            let vertex_alpha_at = at("u_vertex_alpha");
            let bend_at = at("u_bend");
            bind_joints(p);
            let instanced_at = at("u_instanced");
            let wind_at = at("u_wind");
            // SPEC-L.7.4: with lines, what is lit first, then the lines, then
            // the unlit and what is seen through.
            let inks = layer.toon.filter(|_| lines && !in_mirror);
            let (mut order, inks_at) = scene3d::drawing_order(drawn, inks.is_some());
            from_the_front(&mut order, inks_at, drawn, &lots, &deep);
            for (turn, i) in order.into_iter().map(Some).chain([None]).enumerate() {
                if let Some(t) = inks.filter(|_| turn == inks_at) {
                    let shaft = shafts(layer.look);
                    let exposure = layer.look.map_or(1.0, |l| l.exposure);
                    self.lay_lines(gl, sc, t.ink_rgb, exposure, shaft);
                    gl.use_program(Some(p));
                }
                let Some(i) = i else { break };
                let (d, draw, row, cut, lot) = (&drawn[i], &buffers[i], rows[i], &cuts[i], lots[i]);
                // Water and what is laid over are not in the mirror
                // (SPEC-L.23.1).
                if (in_mirror && (d.water.is_some() || d.blend.is_some())) || lot == Lot::Rest {
                    continue;
                }
                gl.uniform_1_i32(instanced_at.as_ref(), i32::from(lot != Lot::One));
                set_wind(gl, wind_at.as_ref(), layer.wind_for(d));
                gl.uniform_1_i32(vertex_alpha_at.as_ref(), i32::from(d.made.is_some()));
                // SPEC-L.21.1: a CUT's edge.
                set_holes(gl, &cut_at, cut.as_ref().map(|(_, holes)| holes));
                let mesh = d.mesh;
                gl.uniform_1_i32(turned_at.as_ref(), i32::from(d.joints.is_some()));
                gl.uniform_1_i32(bend_at.as_ref(), row);
                let flags = i32::from(mesh.flags);
                // SPEC-H.3.2: a GLASS is laid over the samples, premultiplied,
                // and leaves their depth.
                match d.blend {
                    None => {
                        gl.disable(gles::BLEND);
                        gl.depth_mask(true);
                        gl.uniform_1_i32(blend_at.as_ref(), 0);
                        gl.uniform_1_f32(opacity_at.as_ref(), 1.0);
                    }
                    Some(b) => {
                        gl.enable(gles::BLEND);
                        gl.depth_mask(false);
                        if b.additive {
                            gl.blend_func(gles::ONE, gles::ONE);
                        } else {
                            gl.blend_func(gles::ONE, gles::ONE_MINUS_SRC_ALPHA);
                        }
                        gl.uniform_1_i32(blend_at.as_ref(), if b.additive { 2 } else { 1 });
                        gl.uniform_1_f32(opacity_at.as_ref(), b.opacity);
                    }
                }
                gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &mat4(&mesh.matrix));
                gl.uniform_matrix_3_f32_slice(
                    normal_at.as_ref(),
                    false,
                    &normal_cols(&mesh.matrix),
                );
                gl.uniform_3_f32(tint_at.as_ref(), mesh.tint[0], mesh.tint[1], mesh.tint[2]);
                gl.uniform_1_f32(gloss_at.as_ref(), mesh.gloss);
                gl.uniform_1_i32(unlit_at.as_ref(), i32::from(flags & m3::UNLIT != 0));
                gl.uniform_1_i32(receive_at.as_ref(), i32::from(d.receives()));
                gl.uniform_1_i32(has_tex_at.as_ref(), i32::from(d.image.is_some()));
                // SPEC-I.3.6: a lit MESH whose image has a relief.
                let relief = if d.blend.is_none() && flags & m3::UNLIT == 0 {
                    layer.relief_of(mesh.image).unwrap_or(0.0)
                } else {
                    0.0
                };
                gl.uniform_1_f32(relief_at.as_ref(), relief);
                // SPEC-L.11.1: a lit MESH whose image has a RIM.
                let rim = layer
                    .rim_of(mesh.image)
                    .filter(|_| d.blend.is_none() && flags & m3::UNLIT == 0 && d.image.is_some());
                gl.uniform_1_f32(rim_at.as_ref(), rim.map_or(0.0, |r| r.strength));
                // SPEC-L.27.1: a lit MESH whose image has a SHEER.
                let sheer = layer.sheer_of(mesh.image).filter(|_| {
                    d.blend.is_none()
                        && d.water.is_none()
                        && flags & m3::UNLIT == 0
                        && d.image.is_some()
                });
                gl.uniform_1_f32(sheer_at.as_ref(), sheer.unwrap_or(0.0));
                gl.uniform_1_f32(rim_width_at.as_ref(), rim.map_or(1.0, |r| r.width));
                // SPEC-L.15: a WATER's colour, time and waves.
                gl.uniform_1_i32(water_at.as_ref(), i32::from(d.water.is_some()));
                if let Some(wt) = d.water {
                    let c = wt.colour;
                    gl.uniform_3_f32(water_colour_at.as_ref(), c[0], c[1], c[2]);
                    for (w, at) in wt.waves.iter().zip(&waves_at) {
                        let gone = scene3d::wave_phase(w[1], w[3], wt.time);
                        let k = core::f32::consts::TAU / w[1];
                        let way = [k * w[0].cos(), k * w[0].sin()];
                        gl.uniform_4_f32(at.as_ref(), way[0], way[1], w[2], gone);
                    }
                }
                // SPEC-L.19.1: a lit MESH whose image has a MATTER, its map.
                let matter = layer
                    .matter_of(mesh.image)
                    .filter(|_| d.blend.is_none() && flags & m3::UNLIT == 0 && d.image.is_some());
                gl.uniform_1_i32(has_map_at.as_ref(), i32::from(matter.is_some()));
                gl.uniform_1_f32(glow_at.as_ref(), matter.map_or(0.0, |m| m.glow));
                if let Some(m) = matter {
                    let t = self.image(gl, images, m.map, linear)?;
                    gl.active_texture(gles::TEXTURE0 + MAP_UNIT);
                    gl.bind_texture(gles::TEXTURE_2D, Some(t));
                    gl.active_texture(gles::TEXTURE0);
                }
                if d.image.is_some() {
                    let t = self.image(gl, images, mesh.image, linear)?;
                    gl.bind_texture(gles::TEXTURE_2D, Some(t));
                }
                match (lot, instances) {
                    (Lot::Lead(n, base), Some(vbo)) => issue_instanced(gl, draw, n, base, vbo),
                    _ => draw.issue(gl),
                }
            }
            if let (true, Some((f, resolved, _))) = (in_mirror, mirror_frame) {
                // Each pixel the mean of its samples: the colours they got over
                // 4, and how many got one over 4 (SPEC-L.23.1).
                gl.bind_framebuffer(gles::READ_FRAMEBUFFER, Some(f));
                gl.bind_framebuffer(gles::DRAW_FRAMEBUFFER, Some(resolved));
                gl.blit_framebuffer(
                    0,
                    0,
                    w as i32,
                    h as i32,
                    0,
                    0,
                    w as i32,
                    h as i32,
                    gles::COLOR_BUFFER_BIT,
                    gles::NEAREST,
                );
                gl.bind_framebuffer(gles::FRAMEBUFFER, None);
            }
        }
        gl.bind_vertex_array(None);
        gl.disable(gles::DEPTH_TEST);
        gl.disable(gles::BLEND);
        gl.depth_mask(true);
        if let Some(look) = layer.look {
            // The shafts, the glow, the curve and the picture's colour,
            // into the page.
            let shafts = shafts(Some(look));
            // ABI 1.9: the soft part of a FOCUS, from the same pass
            // (SPEC-L.9).
            let focus = layer.focus.filter(|_| layer.focuses()).map(|f| (f, sc.far));
            self.finish_linear(
                gl,
                msaa,
                target,
                w,
                h,
                &look,
                shafts,
                layer.grade.as_ref(),
                focus,
                layer.toon.is_some(),
            )?;
            self.let_go(gl, cache, images);
            return Ok(());
        }
        // The resolve, into the page.
        gl.bind_framebuffer(gles::READ_FRAMEBUFFER, Some(msaa));
        gl.bind_framebuffer(gles::DRAW_FRAMEBUFFER, Some(target));
        gl.blit_framebuffer(
            0,
            0,
            w as i32,
            h as i32,
            0,
            0,
            w as i32,
            h as i32,
            gles::COLOR_BUFFER_BIT,
            gles::NEAREST,
        );
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        self.let_go(gl, cache, images);
        Ok(())
    }

    /// Lets go of the buffers of models no longer living in `images`, and of
    /// the textures of the images it has let go (SPEC-9.3.11).
    unsafe fn let_go(&mut self, gl: &dyn gles::Gl, cache: u64, images: &ImageCache) {
        let gone: Vec<(u64, u32)> = self
            .models
            .keys()
            .filter(|(c, id)| *c == cache && images.models.get(*id).is_none())
            .copied()
            .collect();
        for k in gone {
            self.drop_model(gl, k);
        }
        self.images.retain(|(c, id, _), (t, _)| {
            let held = *c != cache || images.get(*id).is_ok();
            if !held {
                gl.delete_texture(*t);
            }
            held
        });
    }

    unsafe fn drop_model(&mut self, gl: &dyn gles::Gl, k: (u64, u32)) {
        if let Some(g) = self.models.remove(&k) {
            gl.delete_vertex_array(g.vao);
            for b in g.buffers {
                gl.delete_buffer(b);
            }
        }
    }

    /// A page frame was drawn, over a layer or not (`layer`). Models and
    /// images not drawn for [`TTL_FRAMES`] of them are let go, whichever
    /// page they are of, and the multisampled frame as soon as a frame has
    /// no layer: a window that has left a 3D page keeps only the programs
    /// and the shadow map (granskning 0037, fynd 2).
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    pub(crate) unsafe fn page_drawn(&mut self, gl: &dyn gles::Gl, layer: bool) {
        self.frame += 1;
        if !layer {
            // Emptied and not deleted: the arrays of every model drawn with
            // it still point to it, and GL keeps a deleted buffer, with all
            // it holds, until the last of them is gone (granskning 0165).
            if let Some(b) = self.instances {
                gl.bind_buffer(gles::ARRAY_BUFFER, Some(b));
                gl.buffer_data_u8_slice(gles::ARRAY_BUFFER, &[], gles::STREAM_DRAW);
                gl.bind_buffer(gles::ARRAY_BUFFER, None);
            }
            if let Some((t, _)) = self.joints.take() {
                gl.delete_texture(t);
            }
            if let Some((vao, vbo)) = self.made.take() {
                gl.delete_vertex_array(vao);
                gl.delete_buffer(vbo);
            }
            if let Some(m) = self.msaa.take() {
                gl.delete_framebuffer(m.fbo);
                for b in m.buffers {
                    gl.delete_renderbuffer(b);
                }
            }
            if let Some(post) = self.post.as_mut() {
                for t in [post.hdr.take(), post.bytes.take()].into_iter().flatten() {
                    Self::drop_target(gl, t);
                }
                for [a, b] in post.levels.drain(..) {
                    Self::drop_target(gl, a);
                    Self::drop_target(gl, b);
                }
                post.size = (0, 0);
                if let Some(sh) = post.shade.as_mut() {
                    Self::drop_shading_pictures(gl, sh);
                }
            }
        }
        let frame = self.frame;
        // A MIRROR's frame is as large as the window's and FAR's map as the
        // first: kept while layers have them, and a while after.
        if !layer || frame - self.mirror_used > TTL_FRAMES {
            if let Some((m, t)) = self.mirror.take() {
                gl.delete_framebuffer(m.fbo);
                for b in m.buffers {
                    gl.delete_renderbuffer(b);
                }
                Self::drop_target(gl, t);
            }
        }
        if !layer || frame - self.far_used > TTL_FRAMES {
            if let Some((t, f)) = self.far_map.take() {
                gl.delete_framebuffer(f);
                gl.delete_texture(t);
            }
        }
        let stale: Vec<(u64, u32)> = self
            .models
            .iter()
            .filter(|(_, g)| frame - g.used > TTL_FRAMES)
            .map(|(k, _)| *k)
            .collect();
        for k in stale {
            self.drop_model(gl, k);
        }
        let stale: Vec<(u64, u16, bool)> = self
            .images
            .iter()
            .filter(|(_, (_, used))| frame - used > TTL_FRAMES)
            .map(|(k, _)| *k)
            .collect();
        for k in stale {
            if let Some((t, _)) = self.images.remove(&k) {
                gl.delete_texture(t);
            }
        }
    }

    /// How many models and images have buffers, and whether the
    /// multisampled frame is held: for the tests.
    pub(crate) fn held(&self) -> (usize, usize, bool) {
        (self.models.len(), self.images.len(), self.msaa.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-L.17.1: a `MANY`'s instances are each a `MESH`; the GPU draws a
    /// run of them in one call, with each instance's matrix, normal matrix
    /// and tint from a buffer. A `MESH` beside them, and a `MANY` of one,
    /// are drawn alone.
    #[test]
    fn spec_l_17_1_a_manys_instances_are_drawn_in_one_call() {
        use vy_dl::{Many, Mesh, Op, Scene};
        let mut images = crate::ImageCache::empty(0);
        let model = crate::Model {
            positions: vec![[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]],
            normals: vec![[0.0, 0.0, -1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            colors: vec![[255; 3]; 3],
            len: 8 + 36 * 3 + 2 * 3,
            skin: None,
            indices: vec![0, 1, 2],
        };
        images.models.add(model).unwrap();
        let id = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let at = |x: f32| [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let many = |n: usize| {
            Op::Many(Many {
                model: 1,
                image: 0,
                gloss: 0.0,
                flags: 6,
                instances: (0..n).map(|k| (at(k as f32), [1.0, 0.5, 0.25])).collect(),
            })
        };
        let scene = Scene {
            view: id,
            focal: 32.0,
            centre: [16.0, 16.0],
            near: 0.5,
            far: 100.0,
            sun_dir: [0.0, 1.0, 0.0],
            sun: [1.0; 3],
            sky: [0.5; 3],
            ground: [0.5; 3],
            fog: [0.0; 3],
            fog_start: 50.0,
            fog_full: 60.0,
            fog_most: 0.0,
            shadow_centre: [0.0; 3],
            shadow_radius: 10.0,
            shadow_reach: 20.0,
            clear: [0.0; 3],
        };
        let mesh = Op::Mesh(Mesh {
            model: 1,
            matrix: id,
            image: 0,
            tint: [1.0; 3],
            gloss: 0.0,
            flags: 6,
        });
        let ops = [Op::Scene(scene), mesh, many(3), many(1)];
        let layer = scene3d::layer(&ops, &images).unwrap();
        let still = vec![0.0; layer.meshes.len()];
        let (lots, data) = lots(&layer.meshes, &still);
        assert_eq!(
            lots,
            [Lot::One, Lot::Lead(3, 0), Lot::Rest, Lot::Rest, Lot::One]
        );
        assert_eq!(data.len(), 3 * INSTANCE_FLOATS);
        // The second instance: its matrix's rows, its normal matrix's
        // columns and its tint.
        let second = &data[INSTANCE_FLOATS..2 * INSTANCE_FLOATS];
        assert_eq!(&second[..12], &at(1.0));
        assert_eq!(&second[12..21], &normal_cols(&at(1.0)));
        assert_eq!(&second[21..], &[1.0, 0.5, 0.25]);
        assert!(INSTANCE.contains("in vec3 in_tint;"));
        assert_eq!(ATTRIBUTES[INSTANCE_AT as usize], "in_m0");
    }

    /// SPEC-D.7.4, SPEC-D.7.5: the numbers of the frozen rules that the
    /// graphics card's program holds itself, and is not handed, are the
    /// ones of `vy_abi::m3`: the exponent of the highlight, and the 3 x 3
    /// texels of the shadow and their ninth. (The offset and the margin
    /// are handed to it, from the reference's own; the four samples are
    /// GL's, and `vy-shell`'s GL tests hold the picture to the
    /// reference's.)
    #[test]
    fn spec_d_7_5_the_program_has_the_numbers_of_the_rules() {
        let (base, by_gloss) = m3::GLOSS_EXPONENT;
        assert!(
            FRAGMENT.contains(&format!("{base:.1} + {by_gloss:.1} * gloss")),
            "the exponent of the highlight"
        );
        // Three texels a side, the first two as one reading between them
        // that counts twice, and the third for itself.
        let reach = (m3::SHADOW_TAPS / 2) as f32;
        let (pair, last) = (reach - 0.5, reach);
        assert!(
            FRAGMENT.contains(&format!("vec4(at - {pair:.1}, at + {last:.1})")),
            "the texels round the point"
        );
        let texels = (m3::SHADOW_TAPS * m3::SHADOW_TAPS) as f32;
        assert!(FRAGMENT.contains(&format!(
            "+ textureLod(map, vec3(q.zw, z), 0.0)) / {texels:.1};"
        )));
        assert_eq!(SIDE, 2048);
    }

    /// Granskning 0150, fynd 4: the programs read the joints' texture
    /// with the width it is made with, and the 65 536 joints of a list
    /// fill at most its 256 rows of 768 texels, 3 MiB.
    #[test]
    fn spec_l_3_1_the_joints_lie_packed_in_their_texture() {
        assert!(BEND.contains(&format!("const int JOINT_TEXELS = {JOINT_TEXELS};")));
        assert_eq!((JOINT_TEXELS, JOINT_ROWS), (768, 256));
        assert_eq!(
            JOINT_TEXELS as u32 * JOINT_ROWS as u32,
            3 * m3::MAX_LIST_JOINTS
        );
        assert_eq!(JOINT_TEXELS as usize * JOINT_ROWS as usize * 16, 3 << 20);
    }
}
