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
//! What the GPU does not draw as the reference does (the edges of a
//! triangle, a sample's colour rounded before the resolve, depth in 24 or
//! 32 bits) is within SPEC-11.3.3's tolerance; `vy-shell`'s GL tests hold
//! the GPU to it.

use std::collections::HashMap;

use glow::HasContext;
use vy_abi::m3;

use crate::gl::GlError;
use crate::scene3d::{self, Layer, Sun};
use crate::ImageCache;

const SIDE: i32 = m3::SHADOW_MAP_SIDE as i32;

/// Page frames a model or an image may go undrawn before its buffers are
/// let go. The frames are every page frame the window draws, with a layer
/// or without (granskning 0037, fynd 2).
const TTL_FRAMES: u64 = 600;

const VERTEX: &str = r#"
uniform mat4 u_model;
uniform mat3 u_normal;
uniform mat4 u_view;
uniform mat4 u_proj;
uniform bool u_linear;
in vec3 in_pos;
in vec3 in_norm;
in vec2 in_uv;
in vec3 in_col;
out vec3 v_world;
out vec3 v_norm;
out vec2 v_uv;
out vec3 v_col;
out float v_depth;
void main() {
    vec4 wp = u_model * vec4(in_pos, 1.0);
    vec4 e = u_view * wp;
    v_world = wp.xyz;
    v_norm = u_normal * in_norm;
    v_uv = in_uv;
    // SPEC-H.3.3: in linear light a vertex's bytes are sRGB.
    v_col = u_linear
        ? mix(in_col / 12.92, pow((in_col + 0.055) / 1.055, vec3(2.4)), step(vec3(0.04045), in_col))
        : in_col;
    v_depth = e.z;
    gl_Position = u_proj * e;
}
"#;

const FRAGMENT: &str = r#"
uniform sampler2D u_tex;
uniform bool u_has_tex;
uniform vec3 u_tint;
uniform float u_gloss;
uniform bool u_unlit;
uniform bool u_receive;
uniform bool u_shadows;
uniform vec3 u_sun_dir;
uniform vec3 u_sun;
uniform vec3 u_sky;
uniform vec3 u_ground;
uniform vec3 u_eye;
uniform vec3 u_fog;
uniform float u_fog_start;
uniform float u_fog_full;
uniform float u_fog_most;
uniform float u_offset;
uniform float u_margin;
uniform sampler2D u_shadow;
uniform mat4 u_light;
// ABI 1.5 (SPEC appendix H).
uniform bool u_linear;
uniform float u_haze;
uniform int u_lights;
uniform vec3 u_light_at[16];
uniform vec3 u_light_color[16];
uniform float u_light_reach[16];
// 0 a MESH, 1 a GLASS laid over, 2 a GLASS that adds its light.
uniform int u_blend;
uniform float u_opacity;
in vec3 v_world;
in vec3 v_norm;
in vec2 v_uv;
in vec3 v_col;
in float v_depth;
out vec4 f_color;

// SPEC-D.7.5: the share of the 3 x 3 texels round the point, moved along
// its normal, that are not nearer the sun than it less the margin; outside
// the map, lit.
float shadow(vec3 n) {
    vec3 s = (u_light * vec4(v_world + n * u_offset, 1.0)).xyz * 0.5 + 0.5;
    if (any(lessThan(s, vec3(0.0))) || any(greaterThan(s, vec3(1.0)))) {
        return 1.0;
    }
    ivec2 size = textureSize(u_shadow, 0);
    ivec2 at = ivec2(floor(s.xy * vec2(size)));
    float lit = 0.0;
    for (int dy = -1; dy <= 1; dy++) {
        for (int dx = -1; dx <= 1; dx++) {
            ivec2 q = clamp(at + ivec2(dx, dy), ivec2(0), size - 1);
            lit += (s.z - u_margin <= texelFetch(u_shadow, q, 0).r) ? 1.0 : 0.0;
        }
    }
    return lit / 9.0;
}

void main() {
    vec3 base = v_col * u_tint;
    float alpha = u_opacity;
    if (u_has_tex) {
        // In linear light the texture is sRGB: decoded before it is
        // filtered (SPEC-H.3.3).
        vec4 texel = texture(u_tex, v_uv);
        base *= texel.rgb;
        alpha *= texel.a;
    }
    vec3 v = normalize(u_eye - v_world);
    vec3 c;
    if (u_unlit) {
        c = base;
    } else {
        // SPEC-D.7.4.
        vec3 n = normalize(v_norm);
        vec3 l = u_sun_dir;
        vec3 h = normalize(l + v);
        float nl = dot(n, l);
        float sh = nl > 0.0 ? ((u_receive && u_shadows) ? shadow(n) : 1.0) : 0.0;
        vec3 ambient = u_sky * (0.5 + 0.5 * n.y) + u_ground * (0.5 - 0.5 * n.y);
        c = base * (ambient + u_sun * max(nl, 0.0) * sh);
        float exponent = 8.0 + 120.0 * u_gloss;
        if (nl > 0.0) {
            c += u_sun * (u_gloss * pow(max(dot(n, h), 0.0), exponent) * sh);
        }
        // SPEC-H.3.1: the point lights.
        for (int i = 0; i < u_lights; i++) {
            vec3 to = u_light_at[i] - v_world;
            float d = length(to);
            float q = d / u_light_reach[i];
            float near = max(1.0 - q * q * q * q, 0.0);
            float w = near * near / (1.0 + d * d);
            if (w > 0.0 && d > 0.0) {
                vec3 li = to / d;
                float nli = dot(n, li);
                if (nli > 0.0) {
                    vec3 hi = normalize(li + v);
                    c += u_light_color[i] * w
                        * (base * nli + u_gloss * pow(max(dot(n, hi), 0.0), exponent));
                }
            }
        }
        // SPEC-H.3.3: the sky in what shines.
        if (u_linear) {
            float nv = dot(n, v);
            vec3 r = 2.0 * nv * n - v;
            float f = 0.04 + max(u_gloss - 0.04, 0.0) * pow(1.0 - max(nv, 0.0), 5.0);
            c += u_gloss * f * (u_sky * (0.5 + 0.5 * r.y) + u_ground * (0.5 - 0.5 * r.y));
        }
    }
    // SPEC-D.7.6, and SPEC-H.3.3's haze towards the sun.
    float t = clamp((v_depth - u_fog_start) / (u_fog_full - u_fog_start), 0.0, 1.0) * u_fog_most;
    vec3 fog = u_fog;
    if (u_linear) {
        fog += u_sun * u_haze * pow(max(-dot(v, u_sun_dir), 0.0), 8.0);
    }
    if (u_blend != 2) {
        c += (fog - c) * t;
    }
    // SPEC-D.7.6 holds the colour to 0-1, and in linear light to 0-65504,
    // the most a half float holds (SPEC-H.3.3); a GLASS lays that colour
    // (SPEC-H.3.2), premultiplied: times its alpha.
    c = clamp(c, 0.0, u_linear ? 65504.0 : 1.0);
    if (u_blend == 0) {
        f_color = vec4(c, 1.0);
    } else if (u_blend == 1) {
        f_color = vec4(c * alpha, alpha);
    } else {
        f_color = vec4(c * alpha * (1.0 - t), 0.0);
    }
}
"#;

const SHADOW_VERTEX: &str = r#"
uniform mat4 u_model;
uniform mat4 u_light;
in vec3 in_pos;
void main() {
    gl_Position = u_light * u_model * vec4(in_pos, 1.0);
}
"#;

const SHADOW_FRAGMENT: &str = r#"
void main() {}
"#;

/// A triangle over the whole target, for the passes after the layer in
/// linear light (SPEC-H.3.4, SPEC-H.3.5).
const POST_VERTEX: &str = r#"
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

/// The rows of a texture counted down from its top, as the reference counts
/// them (the framebuffers count up). `frame` reads the picture itself: what
/// blending took past a half float, infinite or not a number, is read as
/// the most SPEC-H.3.3 allows. The glow's sizes, in full floats, are read
/// as they are (granskning 0081, fynd 4).
const IMAGE_ROWS: &str = r#"
vec3 at(sampler2D t, ivec2 p) {
    ivec2 size = textureSize(t, 0);
    p = clamp(p, ivec2(0), size - 1);
    return texelFetch(t, ivec2(p.x, size.y - 1 - p.y), 0).rgb;
}
vec3 frame(sampler2D t, ivec2 p) {
    vec3 v = at(t, p);
    return mix(min(v, vec3(65504.0)), vec3(65504.0), isnan(v));
}
ivec2 here(ivec2 size) {
    ivec2 p = ivec2(gl_FragCoord.xy);
    return ivec2(p.x, size.y - 1 - p.y);
}
"#;

/// SPEC-H.3.4: a size of the glow, half the one before; the first from
/// the pixels times the exposure, less what does not glow.
const DOWN: &str = r#"
uniform sampler2D u_src;
uniform ivec2 u_size;
uniform bool u_first;
uniform float u_exposure;
uniform float u_from;
out vec4 f_color;
void main() {
    ivec2 p = here(u_size);
    vec3 sum = vec3(0.0);
    for (int dy = 0; dy <= 1; dy++) {
        for (int dx = 0; dx <= 1; dx++) {
            vec3 v;
            if (u_first) {
                v = max(frame(u_src, 2 * p + ivec2(dx, dy)) * u_exposure - u_from, 0.0);
            } else {
                v = at(u_src, 2 * p + ivec2(dx, dy));
            }
            sum += v;
        }
    }
    f_color = vec4(sum / 4.0, 1.0);
}
"#;

/// SPEC-H.3.4: (1, 4, 6, 4, 1) / 16 along the rows or the columns.
const BLUR: &str = r#"
uniform sampler2D u_src;
uniform ivec2 u_size;
uniform ivec2 u_step;
out vec4 f_color;
void main() {
    ivec2 p = here(u_size);
    vec3 c = (at(u_src, p - 2 * u_step) + at(u_src, p + 2 * u_step)) * (1.0 / 16.0)
        + (at(u_src, p - u_step) + at(u_src, p + u_step)) * (4.0 / 16.0)
        + at(u_src, p) * (6.0 / 16.0);
    f_color = vec4(c, 1.0);
}
"#;

/// SPEC-H.3.3 to SPEC-H.3.5: the pixel times the exposure, the glow's five
/// sizes read bilinearly and added, the curve and sRGB.
const COMPOSITE: &str = r#"
uniform sampler2D u_hdr;
uniform sampler2D u_level[5];
uniform ivec2 u_size;
uniform float u_exposure;
uniform float u_bloom;
out vec4 f_color;
vec3 level(sampler2D t, ivec2 p, float scale) {
    ivec2 size = textureSize(t, 0);
    vec2 q = clamp((vec2(p) + 0.5) / scale - 0.5, vec2(0.0), vec2(size - 1));
    ivec2 i = ivec2(floor(q));
    vec2 a = q - vec2(i);
    vec3 top = mix(at(t, i), at(t, i + ivec2(1, 0)), a.x);
    vec3 bottom = mix(at(t, i + ivec2(0, 1)), at(t, i + ivec2(1, 1)), a.x);
    return mix(top, bottom, a.y);
}
void main() {
    ivec2 p = here(u_size);
    vec3 q = frame(u_hdr, p) * u_exposure;
    if (u_bloom > 0.0) {
        vec3 g = level(u_level[0], p, 2.0) + level(u_level[1], p, 4.0)
            + level(u_level[2], p, 8.0) + level(u_level[3], p, 16.0)
            + level(u_level[4], p, 32.0);
        q += u_bloom * g / 5.0;
    }
    vec3 x = max(q, 0.0);
    vec3 y = clamp(x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
    vec3 s = mix(12.92 * y, 1.055 * pow(y, vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), y));
    f_color = vec4(s, 1.0);
}
"#;

/// A texture with a framebuffer that draws into it.
struct Target {
    tex: glow::Texture,
    fbo: glow::Framebuffer,
    w: i32,
    h: i32,
}

/// What the layer in linear light needs after the frame: the programs of
/// the glow and the curve, the resolved frame and the glow's sizes, each
/// blurred through a second texture of its size.
struct Post {
    down: glow::Program,
    blur: glow::Program,
    composite: glow::Program,
    vao: glow::VertexArray,
    /// The frame and its sizes, for a window of `size`.
    size: (u32, u32),
    hdr: Option<Target>,
    levels: Vec<[Target; 2]>,
}

/// A model's buffers.
struct GpuModel {
    vao: glow::VertexArray,
    buffers: [glow::Buffer; 2],
    count: i32,
    used: u64,
}

/// The multisampled frame, of the page's size: bytes, or in linear light
/// half floats.
struct Msaa {
    fbo: glow::Framebuffer,
    buffers: [glow::Renderbuffer; 2],
    w: u32,
    h: u32,
    hdr: bool,
}

/// The 3D layer's programs, shadow map, frame and buffers, one per GL
/// context; made the first time a frame has a layer.
pub(crate) struct Gl3d {
    program: glow::Program,
    shadow_program: glow::Program,
    shadow_map: glow::Texture,
    shadow_fbo: glow::Framebuffer,
    msaa: Option<Msaa>,
    /// By image cache and model id: ids are never given twice in a cache
    /// (SPEC-D.5.1), and every cache has an id of its own.
    models: HashMap<(u64, u32), GpuModel>,
    /// By image cache and resource id, with their smaller sizes, and
    /// whether it is read as sRGB (in linear light, SPEC-H.3.3).
    images: HashMap<(u64, u16, bool), (glow::Texture, u64)>,
    frame: u64,
    /// The `#version` and precision lines, for the programs made later.
    header: String,
    post: Option<Post>,
}

unsafe fn compile(
    gl: &glow::Context,
    header: &str,
    vertex: &str,
    fragment: &str,
    attributes: &[&str],
) -> Result<glow::Program, GlError> {
    let p = gl.create_program().map_err(GlError::Setup)?;
    let mut shaders = Vec::new();
    for (kind, src) in [
        (glow::VERTEX_SHADER, vertex),
        (glow::FRAGMENT_SHADER, fragment),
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
    pub(crate) unsafe fn new(gl: &glow::Context, header: &str) -> Result<Self, GlError> {
        let program = compile(
            gl,
            header,
            VERTEX,
            FRAGMENT,
            &["in_pos", "in_norm", "in_uv", "in_col"],
        )?;
        let shadow_program = compile(gl, header, SHADOW_VERTEX, SHADOW_FRAGMENT, &["in_pos"])?;
        let shadow_map = gl.create_texture().map_err(GlError::Setup)?;
        gl.bind_texture(glow::TEXTURE_2D, Some(shadow_map));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::DEPTH_COMPONENT32F as i32,
            SIDE,
            SIDE,
            0,
            glow::DEPTH_COMPONENT,
            glow::FLOAT,
            glow::PixelUnpackData::Slice(None),
        );
        for (k, v) in [
            (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
            (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
            (glow::TEXTURE_COMPARE_MODE, glow::NONE),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        let shadow_fbo = gl.create_framebuffer().map_err(GlError::Setup)?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(shadow_fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::DEPTH_ATTACHMENT,
            glow::TEXTURE_2D,
            Some(shadow_map),
            0,
        );
        gl.draw_buffers(&[glow::NONE]);
        gl.read_buffer(glow::NONE);
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        if status != glow::FRAMEBUFFER_COMPLETE {
            return Err(GlError::Setup(format!(
                "the shadow map's framebuffer 0x{status:04X}"
            )));
        }
        Ok(Self {
            program,
            shadow_program,
            shadow_map,
            shadow_fbo,
            msaa: None,
            models: HashMap::new(),
            images: HashMap::new(),
            frame: 0,
            header: header.to_string(),
            post: None,
        })
    }

    /// A texture of `w` x `h` floats with a framebuffer into it, read a
    /// texel at a time: half floats for the frame, which the multisampled
    /// one is resolved into and must match, and full ones for the glow's
    /// sizes, which the exposure may take past what a half float holds
    /// (granskning 0078, fynd 3).
    unsafe fn target(gl: &glow::Context, w: i32, h: i32, full: bool) -> Result<Target, GlError> {
        let tex = gl.create_texture().map_err(GlError::Draw)?;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        let (format, kind) = if full {
            (glow::RGBA32F, glow::FLOAT)
        } else {
            (glow::RGBA16F, glow::HALF_FLOAT)
        };
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            format as i32,
            w,
            h,
            0,
            glow::RGBA,
            kind,
            glow::PixelUnpackData::Slice(None),
        );
        for (k, v) in [
            (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
            (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        let fbo = gl.create_framebuffer().map_err(GlError::Draw)?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(tex),
            0,
        );
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        if status != glow::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(fbo);
            gl.delete_texture(tex);
            return Err(GlError::Unsupported("a framebuffer of floats"));
        }
        Ok(Target { tex, fbo, w, h })
    }

    unsafe fn drop_target(gl: &glow::Context, t: Target) {
        gl.delete_framebuffer(t.fbo);
        gl.delete_texture(t.tex);
    }

    /// The passes after the layer in linear light, with the frame and the
    /// glow's sizes for a `w` x `h` window, made the first time and when the
    /// window changes.
    unsafe fn ensure_post(&mut self, gl: &glow::Context, w: u32, h: u32) -> Result<(), GlError> {
        if self.post.is_none() {
            let shared = |src: &str| format!("{IMAGE_ROWS}{src}");
            let header = self.header.clone();
            let down = compile(gl, &header, POST_VERTEX, &shared(DOWN), &[])?;
            let blur = compile(gl, &header, POST_VERTEX, &shared(BLUR), &[])?;
            let composite = compile(gl, &header, POST_VERTEX, &shared(COMPOSITE), &[])?;
            let vao = gl.create_vertex_array().map_err(GlError::Setup)?;
            self.post = Some(Post {
                down,
                blur,
                composite,
                vao,
                size: (0, 0),
                hdr: None,
                levels: Vec::new(),
            });
        }
        let post = self.post.as_mut().expect("made above");
        if post.size == (w, h) && post.hdr.is_some() {
            return Ok(());
        }
        if let Some(t) = post.hdr.take() {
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

    /// SPEC-H.3.3 to SPEC-H.3.5: the multisampled frame in linear light
    /// resolved, its glow made, and the curve drawn into `target`.
    #[allow(clippy::too_many_arguments)]
    unsafe fn finish_linear(
        &mut self,
        gl: &glow::Context,
        msaa: glow::Framebuffer,
        target: glow::Framebuffer,
        w: u32,
        h: u32,
        look: &vy_dl::Look,
    ) -> Result<(), GlError> {
        self.ensure_post(gl, w, h)?;
        let post = self.post.as_ref().expect("made above");
        let hdr = post.hdr.as_ref().expect("made above");
        // The samples' mean: GL's resolve of the half floats.
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(msaa));
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(hdr.fbo));
        gl.blit_framebuffer(
            0,
            0,
            w as i32,
            h as i32,
            0,
            0,
            w as i32,
            h as i32,
            glow::COLOR_BUFFER_BIT,
            glow::NEAREST,
        );
        gl.disable(glow::BLEND);
        gl.disable(glow::DEPTH_TEST);
        gl.bind_vertex_array(Some(post.vao));
        gl.active_texture(glow::TEXTURE0);
        let pass = |program: glow::Program, into: &Target| {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(into.fbo));
            gl.viewport(0, 0, into.w, into.h);
            gl.use_program(Some(program));
            let at = |name: &str| gl.get_uniform_location(program, name);
            gl.uniform_2_i32(at("u_size").as_ref(), into.w, into.h);
            gl.uniform_1_i32(at("u_src").as_ref(), 0);
        };
        if look.bloom > 0.0 {
            // The sizes, each half the one before (SPEC-H.3.4) ...
            let mut src = hdr.tex;
            for (k, [down, _]) in post.levels.iter().enumerate() {
                let p = post.down;
                pass(p, down);
                let at = |name: &str| gl.get_uniform_location(p, name);
                gl.uniform_1_i32(at("u_first").as_ref(), i32::from(k == 0));
                gl.uniform_1_f32(at("u_exposure").as_ref(), look.exposure);
                gl.uniform_1_f32(at("u_from").as_ref(), look.bloom_from);
                gl.bind_texture(glow::TEXTURE_2D, Some(src));
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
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
                    gl.bind_texture(glow::TEXTURE_2D, Some(from.tex));
                    gl.draw_arrays(glow::TRIANGLES, 0, 3);
                }
            }
        }
        let p = post.composite;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target));
        gl.viewport(0, 0, w as i32, h as i32);
        gl.use_program(Some(p));
        let at = |name: &str| gl.get_uniform_location(p, name);
        gl.uniform_2_i32(at("u_size").as_ref(), w as i32, h as i32);
        gl.uniform_1_f32(at("u_exposure").as_ref(), look.exposure);
        gl.uniform_1_f32(at("u_bloom").as_ref(), look.bloom);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(hdr.tex));
        gl.uniform_1_i32(at("u_hdr").as_ref(), 0);
        for (k, [down, _]) in post.levels.iter().enumerate() {
            gl.active_texture(glow::TEXTURE1 + k as u32);
            gl.bind_texture(glow::TEXTURE_2D, Some(down.tex));
            gl.uniform_1_i32(at(&format!("u_level[{k}]")).as_ref(), 1 + k as i32);
        }
        gl.draw_arrays(glow::TRIANGLES, 0, 3);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_vertex_array(None);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        Ok(())
    }

    unsafe fn ensure_msaa(
        &mut self,
        gl: &glow::Context,
        w: u32,
        h: u32,
        hdr: bool,
    ) -> Result<glow::Framebuffer, GlError> {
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
        let color = gl.create_renderbuffer().map_err(GlError::Setup)?;
        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(color));
        let format = if hdr { glow::RGBA16F } else { glow::RGBA8 };
        gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, 4, format, w as i32, h as i32);
        let depth = gl.create_renderbuffer().map_err(GlError::Setup)?;
        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(depth));
        gl.renderbuffer_storage_multisample(
            glow::RENDERBUFFER,
            4,
            glow::DEPTH_COMPONENT24,
            w as i32,
            h as i32,
        );
        let fbo = gl.create_framebuffer().map_err(GlError::Setup)?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_renderbuffer(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::RENDERBUFFER,
            Some(color),
        );
        gl.framebuffer_renderbuffer(
            glow::FRAMEBUFFER,
            glow::DEPTH_ATTACHMENT,
            glow::RENDERBUFFER,
            Some(depth),
        );
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.bind_renderbuffer(glow::RENDERBUFFER, None);
        self.msaa = Some(Msaa {
            fbo,
            buffers: [color, depth],
            w,
            h,
            hdr,
        });
        if status != glow::FRAMEBUFFER_COMPLETE {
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

    /// The buffers of model `id` of `images`, made the first time it is
    /// drawn.
    unsafe fn model(
        &mut self,
        gl: &glow::Context,
        cache: u64,
        id: u32,
        model: &crate::Model,
    ) -> Result<(glow::VertexArray, i32), GlError> {
        let frame = self.frame;
        if let Some(g) = self.models.get_mut(&(cache, id)) {
            g.used = frame;
            return Ok((g.vao, g.count));
        }
        let bytes = model.to_bytes();
        let n = model.positions.len();
        let header = m3::MODEL_HEADER_BYTES as usize;
        let vertex = m3::VERTEX_BYTES as usize;
        let vao = gl.create_vertex_array().map_err(GlError::Draw)?;
        gl.bind_vertex_array(Some(vao));
        let vbo = gl.create_buffer().map_err(GlError::Draw)?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(
            glow::ARRAY_BUFFER,
            &bytes[header..header + vertex * n],
            glow::STATIC_DRAW,
        );
        let ibo = gl.create_buffer().map_err(GlError::Draw)?;
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
        gl.buffer_data_u8_slice(
            glow::ELEMENT_ARRAY_BUFFER,
            &bytes[header + vertex * n..],
            glow::STATIC_DRAW,
        );
        let stride = vertex as i32;
        for (i, (size, offset)) in [(3, 0), (3, 12), (2, 24)].into_iter().enumerate() {
            gl.enable_vertex_attrib_array(i as u32);
            gl.vertex_attrib_pointer_f32(i as u32, size, glow::FLOAT, false, stride, offset);
        }
        // The colour: three bytes over 255 (SPEC-D.5.1).
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 3, glow::UNSIGNED_BYTE, true, stride, 32);
        gl.bind_vertex_array(None);
        let count = model.indices.len() as i32;
        self.models.insert(
            (cache, id),
            GpuModel {
                vao,
                buffers: [vbo, ibo],
                count,
                used: frame,
            },
        );
        Ok((vao, count))
    }

    /// The texture of resource `id`, with the smaller sizes the reference
    /// makes and keeps with the image (SPEC-D.7.3).
    unsafe fn image(
        &mut self,
        gl: &glow::Context,
        images: &ImageCache,
        id: u16,
        srgb: bool,
    ) -> Result<glow::Texture, GlError> {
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
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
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
                glow::TEXTURE_2D,
                level as i32,
                if srgb {
                    glow::SRGB8_ALPHA8
                } else {
                    glow::RGBA8
                } as i32,
                side as i32,
                side as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(data)),
            );
        }
        for (k, v) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::REPEAT),
            (glow::TEXTURE_WRAP_T, glow::REPEAT),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAX_LEVEL,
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
        gl: &glow::Context,
        target: glow::Framebuffer,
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
        gl.disable(glow::SCISSOR_TEST);
        gl.disable(glow::BLEND);
        gl.disable(glow::CULL_FACE);
        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LESS);
        gl.depth_mask(true);
        let mut buffers = Vec::with_capacity(drawn.len());
        for d in drawn {
            buffers.push(self.model(gl, cache, d.mesh.model, d.model)?);
        }
        // SPEC-D.7.5: the sun's shadow map.
        if shadows {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.shadow_fbo));
            gl.viewport(0, 0, SIDE, SIDE);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            let p = self.shadow_program;
            gl.use_program(Some(p));
            gl.uniform_matrix_4_f32_slice(
                gl.get_uniform_location(p, "u_light").as_ref(),
                false,
                &light,
            );
            let model_at = gl.get_uniform_location(p, "u_model");
            for (d, &(vao, count)) in drawn.iter().zip(&buffers) {
                if !d.casts() {
                    continue;
                }
                gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &mat4(&d.mesh.matrix));
                gl.bind_vertex_array(Some(vao));
                gl.draw_elements(glow::TRIANGLES, count, glow::UNSIGNED_SHORT, 0);
            }
        }
        // The frame, 4 x multisampled.
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(msaa));
        gl.viewport(0, 0, w as i32, h as i32);
        let clear = sc.clear.map(|c| c.clamp(0.0, 1.0));
        gl.clear_color(clear[0], clear[1], clear[2], 1.0);
        gl.clear_depth_f32(1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        let p = self.program;
        gl.use_program(Some(p));
        let at = |name: &str| gl.get_uniform_location(p, name);
        let v3 = |name: &str, v: [f32; 3]| gl.uniform_3_f32(at(name).as_ref(), v[0], v[1], v[2]);
        let f1 = |name: &str, v: f32| gl.uniform_1_f32(at(name).as_ref(), v);
        gl.uniform_matrix_4_f32_slice(at("u_view").as_ref(), false, &mat4(&sc.view));
        gl.uniform_matrix_4_f32_slice(at("u_proj").as_ref(), false, &projection(sc, w, h, scale));
        gl.uniform_matrix_4_f32_slice(at("u_light").as_ref(), false, &light);
        v3("u_sun_dir", scene3d::sun_direction(sc.sun_dir));
        v3("u_sun", sc.sun);
        v3("u_sky", sc.sky);
        v3("u_ground", sc.ground);
        v3("u_eye", scene3d::eye_in_world(&sc.view));
        v3("u_fog", sc.fog);
        f1("u_fog_start", sc.fog_start);
        f1("u_fog_full", sc.fog_full);
        f1("u_fog_most", sc.fog_most);
        f1("u_offset", scene3d::shadow_offset(sc.shadow_radius));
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
        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.shadow_map));
        gl.uniform_1_i32(at("u_shadow").as_ref(), 1);
        gl.uniform_1_i32(at("u_tex").as_ref(), 0);
        gl.active_texture(glow::TEXTURE0);
        let (model_at, normal_at) = (at("u_model"), at("u_normal"));
        let (tint_at, gloss_at) = (at("u_tint"), at("u_gloss"));
        let (unlit_at, receive_at, has_tex_at) = (at("u_unlit"), at("u_receive"), at("u_has_tex"));
        let (blend_at, opacity_at) = (at("u_blend"), at("u_opacity"));
        for (d, &(vao, count)) in drawn.iter().zip(&buffers) {
            let mesh = d.mesh;
            let flags = i32::from(mesh.flags);
            // SPEC-H.3.2: a GLASS is laid over the samples, premultiplied,
            // and leaves their depth.
            match d.blend {
                None => {
                    gl.disable(glow::BLEND);
                    gl.depth_mask(true);
                    gl.uniform_1_i32(blend_at.as_ref(), 0);
                    gl.uniform_1_f32(opacity_at.as_ref(), 1.0);
                }
                Some(b) => {
                    gl.enable(glow::BLEND);
                    gl.depth_mask(false);
                    if b.additive {
                        gl.blend_func(glow::ONE, glow::ONE);
                    } else {
                        gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                    }
                    gl.uniform_1_i32(blend_at.as_ref(), if b.additive { 2 } else { 1 });
                    gl.uniform_1_f32(opacity_at.as_ref(), b.opacity);
                }
            }
            gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &mat4(&mesh.matrix));
            let nm = scene3d::normal_matrix(&mesh.matrix);
            let mut cols = [0.0f32; 9];
            for c in 0..3 {
                for r in 0..3 {
                    cols[c * 3 + r] = nm[r][c];
                }
            }
            gl.uniform_matrix_3_f32_slice(normal_at.as_ref(), false, &cols);
            gl.uniform_3_f32(tint_at.as_ref(), mesh.tint[0], mesh.tint[1], mesh.tint[2]);
            gl.uniform_1_f32(gloss_at.as_ref(), mesh.gloss);
            gl.uniform_1_i32(unlit_at.as_ref(), i32::from(flags & m3::UNLIT != 0));
            gl.uniform_1_i32(receive_at.as_ref(), i32::from(d.receives()));
            gl.uniform_1_i32(has_tex_at.as_ref(), i32::from(d.image.is_some()));
            if d.image.is_some() {
                let t = self.image(gl, images, mesh.image, linear)?;
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
            }
            gl.bind_vertex_array(Some(vao));
            gl.draw_elements(glow::TRIANGLES, count, glow::UNSIGNED_SHORT, 0);
        }
        gl.bind_vertex_array(None);
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::BLEND);
        gl.depth_mask(true);
        if let Some(look) = layer.look {
            // The glow and the curve, into the page.
            self.finish_linear(gl, msaa, target, w, h, &look)?;
            self.let_go(gl, cache, images);
            return Ok(());
        }
        // The resolve, into the page.
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(msaa));
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(target));
        gl.blit_framebuffer(
            0,
            0,
            w as i32,
            h as i32,
            0,
            0,
            w as i32,
            h as i32,
            glow::COLOR_BUFFER_BIT,
            glow::NEAREST,
        );
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        self.let_go(gl, cache, images);
        Ok(())
    }

    /// Lets go of the buffers of models no longer living in `images`.
    unsafe fn let_go(&mut self, gl: &glow::Context, cache: u64, images: &ImageCache) {
        let gone: Vec<(u64, u32)> = self
            .models
            .keys()
            .filter(|(c, id)| *c == cache && images.models.get(*id).is_none())
            .copied()
            .collect();
        for k in gone {
            self.drop_model(gl, k);
        }
    }

    unsafe fn drop_model(&mut self, gl: &glow::Context, k: (u64, u32)) {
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
    pub(crate) unsafe fn page_drawn(&mut self, gl: &glow::Context, layer: bool) {
        self.frame += 1;
        if !layer {
            if let Some(m) = self.msaa.take() {
                gl.delete_framebuffer(m.fbo);
                for b in m.buffers {
                    gl.delete_renderbuffer(b);
                }
            }
            if let Some(post) = self.post.as_mut() {
                if let Some(t) = post.hdr.take() {
                    Self::drop_target(gl, t);
                }
                for [a, b] in post.levels.drain(..) {
                    Self::drop_target(gl, a);
                    Self::drop_target(gl, b);
                }
                post.size = (0, 0);
            }
        }
        let frame = self.frame;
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
            FRAGMENT.contains(&format!("{base:.1} + {by_gloss:.1} * u_gloss")),
            "the exponent of the highlight"
        );
        let reach = m3::SHADOW_TAPS / 2;
        for axis in ["dy", "dx"] {
            assert!(
                FRAGMENT.contains(&format!(
                    "for (int {axis} = -{reach}; {axis} <= {reach}; {axis}++)"
                )),
                "the texels round the point, along {axis}"
            );
        }
        let texels = (m3::SHADOW_TAPS * m3::SHADOW_TAPS) as f32;
        assert!(FRAGMENT.contains(&format!("return lit / {texels:.1};")));
        assert_eq!(SIDE, 2048);
    }
}
