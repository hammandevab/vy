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
    v_col = in_col;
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
    if (u_has_tex) {
        base *= texture(u_tex, v_uv).rgb;
    }
    vec3 c;
    if (u_unlit) {
        c = base;
    } else {
        // SPEC-D.7.4.
        vec3 n = normalize(v_norm);
        vec3 l = u_sun_dir;
        vec3 v = normalize(u_eye - v_world);
        vec3 h = normalize(l + v);
        float nl = dot(n, l);
        float sh = nl > 0.0 ? ((u_receive && u_shadows) ? shadow(n) : 1.0) : 0.0;
        vec3 ambient = u_sky * (0.5 + 0.5 * n.y) + u_ground * (0.5 - 0.5 * n.y);
        c = base * (ambient + u_sun * max(nl, 0.0) * sh);
        if (nl > 0.0) {
            c += u_sun * (u_gloss * pow(max(dot(n, h), 0.0), 8.0 + 120.0 * u_gloss) * sh);
        }
    }
    // SPEC-D.7.6.
    float t = clamp((v_depth - u_fog_start) / (u_fog_full - u_fog_start), 0.0, 1.0) * u_fog_most;
    c += (u_fog - c) * t;
    f_color = vec4(clamp(c, 0.0, 1.0), 1.0);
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

/// A model's buffers.
struct GpuModel {
    vao: glow::VertexArray,
    buffers: [glow::Buffer; 2],
    count: i32,
    used: u64,
}

/// The multisampled frame, of the page's size.
struct Msaa {
    fbo: glow::Framebuffer,
    buffers: [glow::Renderbuffer; 2],
    w: u32,
    h: u32,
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
    /// By image cache and resource id, with their smaller sizes.
    images: HashMap<(u64, u16), (glow::Texture, u64)>,
    frame: u64,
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
        })
    }

    unsafe fn ensure_msaa(
        &mut self,
        gl: &glow::Context,
        w: u32,
        h: u32,
    ) -> Result<glow::Framebuffer, GlError> {
        if let Some(m) = self.msaa.as_ref().filter(|m| (m.w, m.h) == (w, h)) {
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
        gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, 4, glow::RGBA8, w as i32, h as i32);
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
        });
        if status != glow::FRAMEBUFFER_COMPLETE {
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
    ) -> Result<glow::Texture, GlError> {
        let cache = images.id();
        let frame = self.frame;
        if let Some((t, used)) = self.images.get_mut(&(cache, id)) {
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
        // share one format. The shader takes the colour, not the alpha.
        for level in 0..mips.levels() {
            let side = mips.side(level);
            let rgba: Vec<u8>;
            let data = match level {
                0 => &mips.base.data[..],
                l => {
                    rgba = mips.mips.smaller[l - 1]
                        .1
                        .iter()
                        .flat_map(|t| [t[0], t[1], t[2], 255])
                        .collect();
                    &rgba[..]
                }
            };
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                level as i32,
                glow::RGBA8 as i32,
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
        self.images.insert((cache, id), (t, frame));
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
        let msaa = self.ensure_msaa(gl, w, h)?;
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
        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.shadow_map));
        gl.uniform_1_i32(at("u_shadow").as_ref(), 1);
        gl.uniform_1_i32(at("u_tex").as_ref(), 0);
        gl.active_texture(glow::TEXTURE0);
        let (model_at, normal_at) = (at("u_model"), at("u_normal"));
        let (tint_at, gloss_at) = (at("u_tint"), at("u_gloss"));
        let (unlit_at, receive_at, has_tex_at) = (at("u_unlit"), at("u_receive"), at("u_has_tex"));
        for (d, &(vao, count)) in drawn.iter().zip(&buffers) {
            let mesh = d.mesh;
            let flags = i32::from(mesh.flags);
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
                let t = self.image(gl, images, mesh.image)?;
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
            }
            gl.bind_vertex_array(Some(vao));
            gl.draw_elements(glow::TRIANGLES, count, glow::UNSIGNED_SHORT, 0);
        }
        gl.bind_vertex_array(None);
        gl.disable(glow::DEPTH_TEST);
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
        let stale: Vec<(u64, u16)> = self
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
