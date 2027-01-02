//! The GL the GPU path (`vy_render::gl`) draws with: the calls, constants
//! and handles of OpenGL ES 3.0 that it uses, and no others
//! (docs/webb/W3.md). A context gives them by implementing [`Gl`]:
//!
//! - the window's, through `glow` (feature `gl`): each call is `glow`'s
//!   call of the same name, with the same arguments;
//! - the web view's core, through WebGL 2: each call
//!   is the WebGL 2 call of the same name in the glue
//!   (`tools/webb-prov/src/webgl.rs`).
//!
//! The names and signatures are `glow`'s, so that the path reads as it
//! did; the handles are numbers, as GL's own names are. One call here is
//! one call of GL: nothing is put together, queued or interpreted.
#![allow(missing_docs)]

use std::num::NonZeroU32;

macro_rules! constants {
    ($($name:ident = $value:expr;)*) => {
        $(pub const $name: u32 = $value;)*
        /// Every constant, by name, for the test that holds them to
        /// `glow`'s.
        #[cfg(all(test, feature = "gl"))]
        pub(crate) const ALL: &[(&str, u32)] = &[$((stringify!($name), $value)),*];
    };
}

constants! {
    ARRAY_BUFFER = 0x8892;
    BLEND = 0x0BE2;
    CLAMP_TO_EDGE = 0x812F;
    COLOR_ATTACHMENT0 = 0x8CE0;
    COLOR_BUFFER_BIT = 0x0000_4000;
    COMPARE_REF_TO_TEXTURE = 0x884E;
    CULL_FACE = 0x0B44;
    DEPTH_ATTACHMENT = 0x8D00;
    DEPTH_BUFFER_BIT = 0x0000_0100;
    DEPTH_COMPONENT = 0x1902;
    DEPTH_COMPONENT24 = 0x81A6;
    DEPTH_COMPONENT32F = 0x8CAC;
    DEPTH_TEST = 0x0B71;
    DRAW_FRAMEBUFFER = 0x8CA9;
    ELEMENT_ARRAY_BUFFER = 0x8893;
    FLOAT = 0x1406;
    FRAGMENT_SHADER = 0x8B30;
    FRAMEBUFFER = 0x8D40;
    FRAMEBUFFER_COMPLETE = 0x8CD5;
    HALF_FLOAT = 0x140B;
    INT = 0x1404;
    LEQUAL = 0x0203;
    LESS = 0x0201;
    ALWAYS = 0x0207;
    BYTE = 0x1400;
    LINEAR = 0x2601;
    LINEAR_MIPMAP_LINEAR = 0x2703;
    MAX_TEXTURE_SIZE = 0x0D33;
    NEAREST = 0x2600;
    NONE = 0;
    NO_ERROR = 0;
    ONE = 1;
    ONE_MINUS_SRC_ALPHA = 0x0303;
    PACK_ALIGNMENT = 0x0D05;
    R16F = 0x822D;
    R32F = 0x822E;
    R8 = 0x8229;
    READ_FRAMEBUFFER = 0x8CA8;
    RED = 0x1903;
    RENDERBUFFER = 0x8D41;
    RENDERER = 0x1F01;
    REPEAT = 0x2901;
    RGBA = 0x1908;
    RGBA16F = 0x881A;
    RGBA32F = 0x8814;
    RGBA32I = 0x8D82;
    RGBA8 = 0x8058;
    RGBA_INTEGER = 0x8D99;
    SCISSOR_TEST = 0x0C11;
    SHORT = 0x1402;
    SRGB8_ALPHA8 = 0x8C43;
    STATIC_DRAW = 0x88E4;
    STREAM_DRAW = 0x88E0;
    TEXTURE0 = 0x84C0;
    TEXTURE1 = 0x84C1;
    TEXTURE2 = 0x84C2;
    TEXTURE3 = 0x84C3;
    TEXTURE6 = 0x84C6;
    TEXTURE_2D = 0x0DE1;
    TEXTURE_COMPARE_FUNC = 0x884D;
    TEXTURE_COMPARE_MODE = 0x884C;
    TEXTURE_MAG_FILTER = 0x2800;
    TEXTURE_MAX_LEVEL = 0x813D;
    TEXTURE_MIN_FILTER = 0x2801;
    TEXTURE_WRAP_S = 0x2802;
    TEXTURE_WRAP_T = 0x2803;
    TRIANGLES = 0x0004;
    TRIANGLE_STRIP = 0x0005;
    UNPACK_ALIGNMENT = 0x0CF5;
    UNPACK_ROW_LENGTH = 0x0CF2;
    UNSIGNED_BYTE = 0x1401;
    UNSIGNED_INT = 0x1405;
    UNSIGNED_SHORT = 0x1403;
    VERSION = 0x1F02;
    VERTEX_SHADER = 0x8B31;
}

macro_rules! handles {
    ($($name:ident),*) => {
        $(
            /// A GL object's name, never 0.
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
            pub struct $name(pub NonZeroU32);
        )*
    };
}

handles!(
    Shader,
    Program,
    Buffer,
    VertexArray,
    Texture,
    Framebuffer,
    Renderbuffer,
    Timer
);

/// A uniform's location in a program (GL's, which may be 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct UniformLocation(pub u32);

/// Bytes for a texture, or none to leave it undefined (`glow`'s, with
/// the one form the path uses).
pub enum PixelUnpackData<'a> {
    Slice(Option<&'a [u8]>),
}

/// Where `read_pixels` puts what it reads (`glow`'s, with the one form
/// the path uses).
pub enum PixelPackData<'a> {
    Slice(Option<&'a mut [u8]>),
}

/// The version a context speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    /// OpenGL ES (WebGL 2 is OpenGL ES 3.0), not desktop OpenGL.
    pub is_embedded: bool,
}

/// A GL context, current on the calling thread for every call. Each
/// method is the GL call of its name (`glow`'s spelling); its safety is
/// GL's: the context is current and every handle is one of its own.
#[allow(clippy::missing_safety_doc, clippy::too_many_arguments)]
pub trait Gl {
    fn version(&self) -> Version;
    /// A timer of what the card spends on what is drawn until
    /// [`Gl::end_timer`], or none on a context without them.
    unsafe fn begin_timer(&self) -> Option<Timer> {
        None
    }
    unsafe fn end_timer(&self) {}
    /// The nanoseconds of a timer that was ended, once the card is done:
    /// the timer is let go with them.
    unsafe fn timer(&self, _timer: Timer) -> Option<u64> {
        None
    }
    unsafe fn active_texture(&self, unit: u32);
    unsafe fn attach_shader(&self, program: Program, shader: Shader);
    unsafe fn bind_attrib_location(&self, program: Program, index: u32, name: &str);
    unsafe fn bind_buffer(&self, target: u32, buffer: Option<Buffer>);
    unsafe fn bind_framebuffer(&self, target: u32, framebuffer: Option<Framebuffer>);
    unsafe fn bind_renderbuffer(&self, target: u32, renderbuffer: Option<Renderbuffer>);
    unsafe fn bind_texture(&self, target: u32, texture: Option<Texture>);
    unsafe fn bind_vertex_array(&self, vertex_array: Option<VertexArray>);
    unsafe fn blend_func(&self, src: u32, dst: u32);
    unsafe fn blit_framebuffer(
        &self,
        src_x0: i32,
        src_y0: i32,
        src_x1: i32,
        src_y1: i32,
        dst_x0: i32,
        dst_y0: i32,
        dst_x1: i32,
        dst_y1: i32,
        mask: u32,
        filter: u32,
    );
    unsafe fn buffer_data_u8_slice(&self, target: u32, data: &[u8], usage: u32);
    unsafe fn check_framebuffer_status(&self, target: u32) -> u32;
    unsafe fn clear(&self, mask: u32);
    unsafe fn clear_color(&self, red: f32, green: f32, blue: f32, alpha: f32);
    unsafe fn clear_depth_f32(&self, depth: f32);
    unsafe fn compile_shader(&self, shader: Shader);
    unsafe fn create_buffer(&self) -> Result<Buffer, String>;
    unsafe fn create_framebuffer(&self) -> Result<Framebuffer, String>;
    unsafe fn create_program(&self) -> Result<Program, String>;
    unsafe fn create_renderbuffer(&self) -> Result<Renderbuffer, String>;
    unsafe fn create_shader(&self, shader_type: u32) -> Result<Shader, String>;
    unsafe fn create_texture(&self) -> Result<Texture, String>;
    unsafe fn create_vertex_array(&self) -> Result<VertexArray, String>;
    unsafe fn delete_buffer(&self, buffer: Buffer);
    unsafe fn delete_framebuffer(&self, framebuffer: Framebuffer);
    unsafe fn delete_renderbuffer(&self, renderbuffer: Renderbuffer);
    unsafe fn delete_shader(&self, shader: Shader);
    unsafe fn delete_texture(&self, texture: Texture);
    unsafe fn delete_vertex_array(&self, vertex_array: VertexArray);
    unsafe fn depth_func(&self, func: u32);
    unsafe fn depth_mask(&self, value: bool);
    unsafe fn detach_shader(&self, program: Program, shader: Shader);
    unsafe fn disable(&self, parameter: u32);
    unsafe fn disable_vertex_attrib_array(&self, index: u32);
    unsafe fn draw_arrays(&self, mode: u32, first: i32, count: i32);
    unsafe fn draw_arrays_instanced(&self, mode: u32, first: i32, count: i32, instance_count: i32);
    unsafe fn draw_buffers(&self, buffers: &[u32]);
    unsafe fn draw_elements(&self, mode: u32, count: i32, element_type: u32, offset: i32);
    unsafe fn draw_elements_instanced(
        &self,
        mode: u32,
        count: i32,
        element_type: u32,
        offset: i32,
        instance_count: i32,
    );
    unsafe fn enable(&self, parameter: u32);
    unsafe fn enable_vertex_attrib_array(&self, index: u32);
    unsafe fn framebuffer_renderbuffer(
        &self,
        target: u32,
        attachment: u32,
        renderbuffer_target: u32,
        renderbuffer: Option<Renderbuffer>,
    );
    unsafe fn framebuffer_texture_2d(
        &self,
        target: u32,
        attachment: u32,
        texture_target: u32,
        texture: Option<Texture>,
        level: i32,
    );
    unsafe fn get_error(&self) -> u32;
    unsafe fn get_parameter_i32(&self, parameter: u32) -> i32;
    unsafe fn get_parameter_string(&self, parameter: u32) -> String;
    unsafe fn get_program_info_log(&self, program: Program) -> String;
    unsafe fn get_program_link_status(&self, program: Program) -> bool;
    unsafe fn get_shader_compile_status(&self, shader: Shader) -> bool;
    unsafe fn get_shader_info_log(&self, shader: Shader) -> String;
    unsafe fn get_uniform_location(&self, program: Program, name: &str) -> Option<UniformLocation>;
    unsafe fn link_program(&self, program: Program);
    unsafe fn pixel_store_i32(&self, parameter: u32, value: i32);
    unsafe fn read_buffer(&self, src: u32);
    unsafe fn read_pixels(
        &self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        format: u32,
        gltype: u32,
        pixels: PixelPackData,
    );
    unsafe fn renderbuffer_storage(
        &self,
        target: u32,
        internal_format: u32,
        width: i32,
        height: i32,
    );
    unsafe fn renderbuffer_storage_multisample(
        &self,
        target: u32,
        samples: i32,
        internal_format: u32,
        width: i32,
        height: i32,
    );
    unsafe fn scissor(&self, x: i32, y: i32, width: i32, height: i32);
    unsafe fn shader_source(&self, shader: Shader, source: &str);
    unsafe fn tex_image_2d(
        &self,
        target: u32,
        level: i32,
        internal_format: i32,
        width: i32,
        height: i32,
        border: i32,
        format: u32,
        ty: u32,
        pixels: PixelUnpackData,
    );
    unsafe fn tex_parameter_i32(&self, target: u32, parameter: u32, value: i32);
    unsafe fn tex_sub_image_2d(
        &self,
        target: u32,
        level: i32,
        x_offset: i32,
        y_offset: i32,
        width: i32,
        height: i32,
        format: u32,
        ty: u32,
        pixels: PixelUnpackData,
    );
    unsafe fn uniform_1_f32(&self, location: Option<&UniformLocation>, x: f32);
    unsafe fn uniform_1_f32_slice(&self, location: Option<&UniformLocation>, v: &[f32]);
    unsafe fn uniform_1_i32(&self, location: Option<&UniformLocation>, x: i32);
    unsafe fn uniform_2_f32(&self, location: Option<&UniformLocation>, x: f32, y: f32);
    unsafe fn uniform_2_i32(&self, location: Option<&UniformLocation>, x: i32, y: i32);
    unsafe fn uniform_3_f32(&self, location: Option<&UniformLocation>, x: f32, y: f32, z: f32);
    unsafe fn uniform_3_f32_slice(&self, location: Option<&UniformLocation>, v: &[f32]);
    unsafe fn uniform_4_f32(
        &self,
        location: Option<&UniformLocation>,
        x: f32,
        y: f32,
        z: f32,
        w: f32,
    );
    unsafe fn uniform_matrix_3_f32_slice(
        &self,
        location: Option<&UniformLocation>,
        transpose: bool,
        v: &[f32],
    );
    unsafe fn uniform_matrix_4_f32_slice(
        &self,
        location: Option<&UniformLocation>,
        transpose: bool,
        v: &[f32],
    );
    unsafe fn use_program(&self, program: Option<Program>);
    unsafe fn vertex_attrib_divisor(&self, index: u32, divisor: u32);
    unsafe fn vertex_attrib_pointer_f32(
        &self,
        index: u32,
        size: i32,
        data_type: u32,
        normalized: bool,
        stride: i32,
        offset: i32,
    );
    unsafe fn vertex_attrib_pointer_i32(
        &self,
        index: u32,
        size: i32,
        data_type: u32,
        stride: i32,
        offset: i32,
    );
    unsafe fn viewport(&self, x: i32, y: i32, width: i32, height: i32);
}

/// A uniform that is set before each draw, and is not when it is what it
/// was: a browser takes longer to be asked than to draw.
#[derive(Debug)]
pub struct Said {
    at: Option<UniformLocation>,
    last: Option<[u32; 4]>,
}

#[allow(clippy::missing_safety_doc)]
impl Said {
    pub unsafe fn of(gl: &dyn Gl, p: Program, name: &str) -> Said {
        Said {
            at: gl.get_uniform_location(p, name),
            last: None,
        }
    }

    fn is_new(&mut self, v: [u32; 4]) -> bool {
        self.last.replace(v) != Some(v)
    }

    pub unsafe fn int(&mut self, gl: &dyn Gl, v: i32) {
        if self.is_new([v as u32, 0, 0, 0]) {
            gl.uniform_1_i32(self.at.as_ref(), v);
        }
    }

    pub unsafe fn float(&mut self, gl: &dyn Gl, v: f32) {
        if self.is_new([v.to_bits(), 0, 0, 0]) {
            gl.uniform_1_f32(self.at.as_ref(), v);
        }
    }

    pub unsafe fn four(&mut self, gl: &dyn Gl, v: [f32; 4]) {
        if self.is_new(v.map(f32::to_bits)) {
            gl.uniform_4_f32(self.at.as_ref(), v[0], v[1], v[2], v[3]);
        }
    }
}

/// A program of two shaders, each after `header`, with `attributes` at the
/// places 0 and up: on its way, for [`linked`] to say of when it is needed.
/// Many that are asked for at once are made beside each other.
#[allow(clippy::missing_safety_doc)]
pub unsafe fn started(
    gl: &dyn Gl,
    header: &str,
    vertex: &str,
    fragment: &str,
    attributes: &[&str],
) -> Result<Program, String> {
    let p = gl.create_program()?;
    for (kind, src) in [(VERTEX_SHADER, vertex), (FRAGMENT_SHADER, fragment)] {
        let sh = gl.create_shader(kind)?;
        gl.shader_source(sh, &format!("{header}{src}"));
        gl.compile_shader(sh);
        gl.attach_shader(p, sh);
        // It goes with the program.
        gl.delete_shader(sh);
    }
    for (i, name) in attributes.iter().enumerate() {
        gl.bind_attrib_location(p, i as u32, name);
    }
    gl.link_program(p);
    Ok(p)
}

/// Why `p` is no program, when it is not.
#[allow(clippy::missing_safety_doc)]
pub unsafe fn linked(gl: &dyn Gl, p: Program) -> Result<(), String> {
    if gl.get_program_link_status(p) {
        return Ok(());
    }
    Err(format!("link: {}", gl.get_program_info_log(p)))
}

/// One that is made and linked.
#[allow(clippy::missing_safety_doc)]
pub unsafe fn program(
    gl: &dyn Gl,
    header: &str,
    vertex: &str,
    fragment: &str,
    attributes: &[&str],
) -> Result<Program, String> {
    let p = started(gl, header, vertex, fragment, attributes)?;
    linked(gl, p).map(|()| p)
}

/// A texture with nearest filtering and edge clamping.
#[allow(clippy::missing_safety_doc)]
pub unsafe fn texture(gl: &dyn Gl) -> Result<Texture, String> {
    let t = gl.create_texture()?;
    gl.bind_texture(TEXTURE_2D, Some(t));
    for (k, v) in [
        (TEXTURE_MIN_FILTER, NEAREST),
        (TEXTURE_MAG_FILTER, NEAREST),
        (TEXTURE_WRAP_S, CLAMP_TO_EDGE),
        (TEXTURE_WRAP_T, CLAMP_TO_EDGE),
    ] {
        gl.tex_parameter_i32(TEXTURE_2D, k, v as i32);
    }
    Ok(t)
}

/// A shelf packer over a `w` × `h` texture.
#[derive(Default)]
pub struct Shelves {
    w: i32,
    h: i32,
    /// (y, height, next x) of each shelf.
    shelves: Vec<(i32, i32, i32)>,
    bottom: i32,
}

impl Shelves {
    /// An empty one.
    pub fn new(w: i32, h: i32) -> Self {
        Self {
            w,
            h,
            ..Self::default()
        }
    }

    /// Room for a `w` × `h` box, with a texel of margin.
    pub fn place(&mut self, w: i32, h: i32) -> Option<(i32, i32)> {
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

/// The mean of each pixel's samples in `from` into `into`, both `w` x `h`.
#[allow(clippy::missing_safety_doc)]
pub unsafe fn resolve(gl: &dyn Gl, from: Framebuffer, into: Framebuffer, w: i32, h: i32) {
    gl.bind_framebuffer(READ_FRAMEBUFFER, Some(from));
    gl.bind_framebuffer(DRAW_FRAMEBUFFER, Some(into));
    let (what, how) = (COLOR_BUFFER_BIT, NEAREST);
    gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, what, how);
}

/// A row-major 3 x 4 matrix as GL's 4 x 4, column by column.
pub fn mat4(m: &[f32; 12]) -> [f32; 16] {
    let mut out = [0.0; 16];
    for c in 0..4 {
        for r in 0..3 {
            out[c * 4 + r] = m[4 * r + c];
        }
    }
    out[15] = 1.0;
    out
}

/// Half a space in the world, where `n · p + d` is not below 0, with `n` of
/// length 1.
pub type Half = [f32; 4];

/// The halves whose common part `rows` of the world must be in to be drawn:
/// `of` says each as so much of each row of it, and so much beside.
pub fn halves(rows: &[f32; 12], of: &[[f32; 4]]) -> Vec<Half> {
    let half = |k: &[f32; 4]| {
        let h: Half = core::array::from_fn(|c| {
            let beside = if c == 3 { k[3] } else { 0.0 };
            k[0] * rows[c] + k[1] * rows[4 + c] + k[2] * rows[8 + c] + beside
        });
        let long = (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt();
        h.map(|v| v / long)
    };
    of.iter().map(half).collect()
}

/// Those of a map, whose rows go from -1 to 1 (SPEC-D.7.5).
pub const MAP: [[f32; 4]; 6] = [
    [1.0, 0.0, 0.0, 1.0],
    [-1.0, 0.0, 0.0, 1.0],
    [0.0, 1.0, 0.0, 1.0],
    [0.0, -1.0, 0.0, 1.0],
    [0.0, 0.0, 1.0, 1.0],
    [0.0, 0.0, -1.0, 1.0],
];

/// What is not outside one of `halves`, of a ball: when the numbers cannot
/// say, it is there.
pub fn there(halves: &[Half], (mid, r): ([f32; 3], f32)) -> bool {
    halves.iter().all(|h| {
        let at = h[0] * mid[0] + h[1] * mid[1] + h[2] * mid[2];
        let slack = 1e-3 + 1e-5 * (at.abs() + h[3].abs() + r);
        // So that what is no number is there.
        let gone = at + h[3] < -(r + slack);
        !gone
    })
}

/// Where in a map what an eye sees may lie: the corners of a polygon round it,
/// one way about, from -1 to 1 on each side of the map and beyond. `view` is
/// the eye's, whose window lies between `window`'s lefts and rights, and its
/// lows and highs, a unit away; `rows` are the map's. It reaches `more` farther on every
/// side. `None` when the numbers do not say.
pub fn footprint(
    view: &[f32; 12],
    window: [[f32; 2]; 2],
    rows: &[[f32; 4]; 3],
    more: f32,
) -> Option<Vec<[f32; 2]>> {
    type V = [f64; 3];
    let dot = |a: V, b: V| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let row = |r: &[f32]| -> V { core::array::from_fn(|k| f64::from(r[k])) };
    let eye: [V; 3] = core::array::from_fn(|k| row(&view[4 * k..]));
    // One that is turned and moved, and neither larger nor askew.
    for (i, a) in eye.iter().enumerate() {
        for (j, b) in eye.iter().enumerate() {
            let one = f64::from(u8::from(i == j));
            if (dot(*a, *b) - one).abs().max(0.0) >= 1e-3 {
                return None;
            }
        }
    }
    let along =
        |by: V| -> V { core::array::from_fn(|k| (0..3).map(|i| by[i] * eye[i][k]).sum::<f64>()) };
    let map = |p: V, at: f64| rows.map(|r| dot(row(&r), p) + at * f64::from(r[3]));
    let from = map(along([3, 7, 11].map(|k| -f64::from(view[k]))), 1.0);
    // Nothing of the map is farther from the eye than this.
    let far = (rows.iter().zip(from))
        .map(|(r, at)| (1.0 + at.abs()).powi(2) / dot(row(r), row(r)))
        .sum::<f64>()
        .sqrt();
    let mut points = vec![from];
    for x in window[0] {
        for y in window[1] {
            let way = map(along([f64::from(x), f64::from(y), 1.0]), 0.0);
            points.push(core::array::from_fn(|k| from[k] + far * way[k]));
        }
    }
    if !points.iter().flatten().all(|v| v.is_finite()) {
        return None;
    }
    // What is as deep as the map: where the lines between those that are and
    // those that are not go out of it. What lies between two lies in it too.
    let more = f64::from(more);
    for side in [-1.0, 1.0] {
        let room = |p: &V| 1.0 + more - side * p[2];
        let (there, gone): (Vec<V>, Vec<V>) = points.iter().partition(|p| room(p) >= 0.0);
        points.clone_from(&there);
        for a in &there {
            for b in &gone {
                let t = room(a) / (room(a) - room(b));
                points.push(core::array::from_fn(|k| a[k] + t * (b[k] - a[k])));
            }
        }
    }
    let mut flat: Vec<[f64; 2]> = (points.iter())
        .flat_map(|p| {
            let by = |x: f64, y: f64| [p[0] + x * more, p[1] + y * more];
            [by(-1.0, -1.0), by(-1.0, 1.0), by(1.0, -1.0), by(1.0, 1.0)]
        })
        .collect();
    flat.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    // The polygon round them: along one side and back along the other.
    let mut round: Vec<[f64; 2]> = Vec::new();
    for back in [false, true] {
        let start = round.len();
        let all: &mut dyn Iterator<Item = &[f64; 2]> = if back {
            &mut flat.iter().rev()
        } else {
            &mut flat.iter()
        };
        for p in all {
            while let [.., a, b] = round[start..] {
                let turn = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
                if turn > 0.0 {
                    break;
                }
                round.pop();
            }
            round.push(*p);
        }
        // The last of one side is the first of the other.
        round.pop();
    }
    Some(round.iter().map(|p| p.map(|v| v as f32)).collect())
}

/// A shadow map of `SIDE` x `SIDE` depths with its framebuffer
/// (SPEC-D.7.5, SPEC-L.25.1).
#[allow(clippy::missing_safety_doc)]
pub unsafe fn shadow_map(gl: &dyn Gl, side: i32) -> Result<(Texture, Framebuffer), String> {
    let shadow_map = gl.create_texture()?;
    gl.bind_texture(TEXTURE_2D, Some(shadow_map));
    gl.tex_image_2d(
        TEXTURE_2D,
        0,
        DEPTH_COMPONENT32F as i32,
        side,
        side,
        0,
        DEPTH_COMPONENT,
        FLOAT,
        PixelUnpackData::Slice(None),
    );
    for (k, v) in [
        // Compared where it is read, and the comparisons blended.
        (TEXTURE_MIN_FILTER, LINEAR),
        (TEXTURE_MAG_FILTER, LINEAR),
        (TEXTURE_COMPARE_MODE, COMPARE_REF_TO_TEXTURE),
        (TEXTURE_COMPARE_FUNC, LEQUAL),
        (TEXTURE_WRAP_S, CLAMP_TO_EDGE),
        (TEXTURE_WRAP_T, CLAMP_TO_EDGE),
    ] {
        gl.tex_parameter_i32(TEXTURE_2D, k, v as i32);
    }
    // Not left where it was made: a mesh with no image binds nothing, and
    // WebGL 2 refuses a draw whose ordinary sampler has a texture that
    // compares on its unit, used or not (INVALID_OPERATION), where
    // desktop GL draws.
    gl.bind_texture(TEXTURE_2D, None);
    let shadow_fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(FRAMEBUFFER, Some(shadow_fbo));
    gl.framebuffer_texture_2d(
        FRAMEBUFFER,
        DEPTH_ATTACHMENT,
        TEXTURE_2D,
        Some(shadow_map),
        0,
    );
    gl.draw_buffers(&[NONE]);
    gl.read_buffer(NONE);
    let status = gl.check_framebuffer_status(FRAMEBUFFER);
    gl.bind_framebuffer(FRAMEBUFFER, None);
    if status != FRAMEBUFFER_COMPLETE {
        return Err(format!("the shadow map's framebuffer 0x{status:04X}"));
    }
    Ok((shadow_map, shadow_fbo))
}

/// The multisampled frame, of the page's size: bytes, or in linear light
/// half floats.
pub struct Msaa {
    pub fbo: Framebuffer,
    buffers: [Renderbuffer; 2],
    pub w: u32,
    pub h: u32,
    pub hdr: bool,
}

/// A 4 x multisampled frame of `w` x `h`, of half floats when `hdr`,
/// with its depth, and what GL says of its framebuffer.
#[allow(clippy::missing_safety_doc)]
pub unsafe fn msaa(gl: &dyn Gl, w: u32, h: u32, hdr: bool) -> Result<(Msaa, u32), String> {
    let color = gl.create_renderbuffer()?;
    gl.bind_renderbuffer(RENDERBUFFER, Some(color));
    let format = if hdr { RGBA16F } else { RGBA8 };
    gl.renderbuffer_storage_multisample(RENDERBUFFER, 4, format, w as i32, h as i32);
    let depth = gl.create_renderbuffer()?;
    gl.bind_renderbuffer(RENDERBUFFER, Some(depth));
    gl.renderbuffer_storage_multisample(RENDERBUFFER, 4, DEPTH_COMPONENT24, w as i32, h as i32);
    let fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(FRAMEBUFFER, Some(fbo));
    gl.framebuffer_renderbuffer(FRAMEBUFFER, COLOR_ATTACHMENT0, RENDERBUFFER, Some(color));
    gl.framebuffer_renderbuffer(FRAMEBUFFER, DEPTH_ATTACHMENT, RENDERBUFFER, Some(depth));
    let status = gl.check_framebuffer_status(FRAMEBUFFER);
    gl.bind_framebuffer(FRAMEBUFFER, None);
    gl.bind_renderbuffer(RENDERBUFFER, None);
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

#[allow(clippy::missing_safety_doc)]
pub unsafe fn drop_msaa(gl: &dyn Gl, m: Msaa) {
    gl.delete_framebuffer(m.fbo);
    for b in m.buffers {
        gl.delete_renderbuffer(b);
    }
}

/// A texture with a framebuffer that draws into it.
pub struct Target {
    pub tex: Texture,
    pub fbo: Framebuffer,
    pub w: i32,
    pub h: i32,
}

/// A texture of `w` x `h` floats with a framebuffer into it, read a
/// texel at a time: half floats for the frame, which the multisampled
/// one is resolved into and must match, and full ones for the glow's
/// sizes, which the exposure may take past what a half float holds
/// (granskning 0078, fynd 3).
#[allow(clippy::missing_safety_doc)]
pub unsafe fn target(gl: &dyn Gl, w: i32, h: i32, full: bool) -> Result<Target, String> {
    if full {
        target_of(gl, w, h, RGBA32F, RGBA, FLOAT)
    } else {
        target_of(gl, w, h, RGBA16F, RGBA, HALF_FLOAT)
    }
}

/// A texture of `w` x `h` of `format` with a framebuffer into it, read
/// a texel at a time.
#[allow(clippy::missing_safety_doc)]
pub unsafe fn target_of(
    gl: &dyn Gl,
    w: i32,
    h: i32,
    format: u32,
    channels: u32,
    kind: u32,
) -> Result<Target, String> {
    let tex = gl.create_texture()?;
    gl.bind_texture(TEXTURE_2D, Some(tex));
    gl.tex_image_2d(
        TEXTURE_2D,
        0,
        format as i32,
        w,
        h,
        0,
        channels,
        kind,
        PixelUnpackData::Slice(None),
    );
    for (k, v) in [
        (TEXTURE_MIN_FILTER, NEAREST),
        (TEXTURE_MAG_FILTER, NEAREST),
        (TEXTURE_WRAP_S, CLAMP_TO_EDGE),
        (TEXTURE_WRAP_T, CLAMP_TO_EDGE),
    ] {
        gl.tex_parameter_i32(TEXTURE_2D, k, v as i32);
    }
    let fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(FRAMEBUFFER, Some(fbo));
    gl.framebuffer_texture_2d(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, Some(tex), 0);
    let status = gl.check_framebuffer_status(FRAMEBUFFER);
    gl.bind_framebuffer(FRAMEBUFFER, None);
    if status != FRAMEBUFFER_COMPLETE {
        gl.delete_framebuffer(fbo);
        gl.delete_texture(tex);
        return Err("a framebuffer of floats".into());
    }
    Ok(Target { tex, fbo, w, h })
}

#[allow(clippy::missing_safety_doc)]
pub unsafe fn drop_target(gl: &dyn Gl, t: Target) {
    gl.delete_framebuffer(t.fbo);
    gl.delete_texture(t.tex);
}

/// A texture of an image in all its sizes, each its side and its RGBA,
/// largest first: blended between them, and over again past its edges.
#[allow(clippy::missing_safety_doc)]
pub unsafe fn image(gl: &dyn Gl, sizes: &[(i32, &[u8])], srgb: bool) -> Result<Texture, String> {
    let t = gl.create_texture()?;
    gl.bind_texture(TEXTURE_2D, Some(t));
    gl.pixel_store_i32(UNPACK_ALIGNMENT, 1);
    gl.pixel_store_i32(UNPACK_ROW_LENGTH, 0);
    let format = if srgb { SRGB8_ALPHA8 } else { RGBA8 } as i32;
    for (level, &(side, data)) in sizes.iter().enumerate() {
        let data = PixelUnpackData::Slice(Some(data));
        let level = level as i32;
        gl.tex_image_2d(
            TEXTURE_2D,
            level,
            format,
            side,
            side,
            0,
            RGBA,
            UNSIGNED_BYTE,
            data,
        );
    }
    for (k, v) in [
        (TEXTURE_MIN_FILTER, LINEAR_MIPMAP_LINEAR as i32),
        (TEXTURE_MAG_FILTER, LINEAR as i32),
        (TEXTURE_WRAP_S, REPEAT as i32),
        (TEXTURE_WRAP_T, REPEAT as i32),
        (TEXTURE_MAX_LEVEL, sizes.len() as i32 - 1),
    ] {
        gl.tex_parameter_i32(TEXTURE_2D, k, v);
    }
    Ok(t)
}

/// What lies in a buffer of vertices, and how far apart they are; and of each
/// attribute how many numbers it is, their kind and where in a vertex they
/// are. [`UNSIGNED_BYTE`]s are over 255, and [`BYTE`]s here as they are, from
/// nothing up.
pub type Vertices<'a> = (&'a [u8], i32, &'a [(i32, u32, i32)]);

/// A vertex array of `all`, whose attributes are numbered from 0 on, with
/// 16-bit `indices`; and its buffers.
#[allow(clippy::missing_safety_doc)]
pub unsafe fn mesh(
    gl: &dyn Gl,
    all: &[Vertices],
    indices: &[u8],
) -> Result<(VertexArray, Vec<Buffer>), String> {
    let vao = gl.create_vertex_array()?;
    gl.bind_vertex_array(Some(vao));
    let mut buffers = Vec::new();
    let mut at = 0;
    for &(bytes, stride, attributes) in all {
        let b = gl.create_buffer()?;
        buffers.push(b);
        gl.bind_buffer(ARRAY_BUFFER, Some(b));
        gl.buffer_data_u8_slice(ARRAY_BUFFER, bytes, STATIC_DRAW);
        for &(size, kind, offset) in attributes {
            let (real, over) = match kind {
                BYTE => (UNSIGNED_BYTE, false),
                k => (k, k == UNSIGNED_BYTE),
            };
            gl.enable_vertex_attrib_array(at);
            gl.vertex_attrib_pointer_f32(at, size, real, over, stride, offset);
            at += 1;
        }
    }
    let b = gl.create_buffer()?;
    buffers.push(b);
    gl.bind_buffer(ELEMENT_ARRAY_BUFFER, Some(b));
    gl.buffer_data_u8_slice(ELEMENT_ARRAY_BUFFER, indices, STATIC_DRAW);
    gl.bind_vertex_array(None);
    Ok((vao, buffers))
}

/// Has `name` in `p`, which is in use, read `t` on `unit`; the first unit is
/// the one spoken of again after.
#[allow(clippy::missing_safety_doc)]
pub unsafe fn read(gl: &dyn Gl, p: Program, name: &str, unit: u32, t: Option<Texture>) {
    gl.active_texture(TEXTURE0 + unit);
    gl.bind_texture(TEXTURE_2D, t);
    gl.uniform_1_i32(gl.get_uniform_location(p, name).as_ref(), unit as i32);
    gl.active_texture(TEXTURE0);
}

/// `data` in the texture `into` of 32-bit floats, `wide` texels a row
/// and at most `most` rows, bound to `unit`; made the first time, and when
/// it has not the rows.
#[allow(clippy::missing_safety_doc)]
pub unsafe fn floats(
    gl: &dyn Gl,
    into: &mut Option<(Texture, i32)>,
    unit: i32,
    mut data: Vec<f32>,
    wide: i32,
    most: i32,
) -> Result<(), String> {
    let row = 4 * wide as usize;
    let height = data.len().div_ceil(row).max(1) as i32;
    data.resize(height as usize * row, 0.0);
    let (tex, room) = match *into {
        Some(t) => t,
        None => (gl.create_texture()?, 0),
    };
    gl.active_texture(TEXTURE0 + unit as u32);
    gl.bind_texture(TEXTURE_2D, Some(tex));
    gl.pixel_store_i32(UNPACK_ALIGNMENT, 4);
    gl.pixel_store_i32(UNPACK_ROW_LENGTH, 0);
    let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
    if height > room {
        // Room for twice the rows, at most those a list fills.
        let rows = (2 * height).clamp(1, most);
        gl.tex_image_2d(
            TEXTURE_2D,
            0,
            RGBA32F as i32,
            wide,
            rows,
            0,
            RGBA,
            FLOAT,
            PixelUnpackData::Slice(None),
        );
        for (k, v) in [
            (TEXTURE_MIN_FILTER, NEAREST),
            (TEXTURE_MAG_FILTER, NEAREST),
            (TEXTURE_WRAP_S, CLAMP_TO_EDGE),
            (TEXTURE_WRAP_T, CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(TEXTURE_2D, k, v as i32);
        }
        gl.tex_parameter_i32(TEXTURE_2D, TEXTURE_MAX_LEVEL, 0);
        *into = Some((tex, rows));
    }
    gl.tex_sub_image_2d(
        TEXTURE_2D,
        0,
        0,
        0,
        wide,
        height,
        RGBA,
        FLOAT,
        PixelUnpackData::Slice(Some(&bytes)),
    );
    gl.active_texture(TEXTURE0);
    Ok(())
}

/// The window's context: every call is `glow`'s of the same name.
#[cfg(feature = "gl")]
mod with_glow {
    use super::*;
    use glow::HasContext;

    fn unpack(p: PixelUnpackData) -> glow::PixelUnpackData {
        match p {
            PixelUnpackData::Slice(s) => glow::PixelUnpackData::Slice(s),
        }
    }

    macro_rules! map {
        ($($ours:ident <=> $theirs:ident),*) => {
            $(
                impl From<$ours> for glow::$theirs {
                    fn from(h: $ours) -> Self {
                        glow::$theirs(h.0)
                    }
                }
                impl From<glow::$theirs> for $ours {
                    fn from(h: glow::$theirs) -> Self {
                        $ours(h.0)
                    }
                }
            )*
        };
    }

    map!(
        Shader <=> NativeShader,
        Program <=> NativeProgram,
        Buffer <=> NativeBuffer,
        VertexArray <=> NativeVertexArray,
        Texture <=> NativeTexture,
        Framebuffer <=> NativeFramebuffer,
        Renderbuffer <=> NativeRenderbuffer
    );

    fn loc(l: Option<&UniformLocation>) -> Option<glow::NativeUniformLocation> {
        l.map(|l| glow::NativeUniformLocation(l.0))
    }

    impl Gl for glow::Context {
        fn version(&self) -> Version {
            let v = HasContext::version(self);
            Version {
                major: v.major,
                minor: v.minor,
                is_embedded: v.is_embedded,
            }
        }
        unsafe fn begin_timer(&self) -> Option<Timer> {
            // Desktop OpenGL has them since 3.3.
            let v = HasContext::version(self);
            if v.is_embedded || (v.major, v.minor) < (3, 3) {
                return None;
            }
            let q = HasContext::create_query(self).ok()?;
            HasContext::begin_query(self, glow::TIME_ELAPSED, q);
            Some(Timer(q.0))
        }
        unsafe fn end_timer(&self) {
            HasContext::end_query(self, glow::TIME_ELAPSED)
        }
        unsafe fn timer(&self, timer: Timer) -> Option<u64> {
            let q = glow::NativeQuery(timer.0);
            if HasContext::get_query_parameter_u32(self, q, glow::QUERY_RESULT_AVAILABLE) == 0 {
                return None;
            }
            let ns = HasContext::get_query_parameter_u32(self, q, glow::QUERY_RESULT);
            HasContext::delete_query(self, q);
            Some(u64::from(ns))
        }
        unsafe fn active_texture(&self, unit: u32) {
            HasContext::active_texture(self, unit)
        }
        unsafe fn attach_shader(&self, program: Program, shader: Shader) {
            HasContext::attach_shader(self, program.into(), shader.into())
        }
        unsafe fn bind_attrib_location(&self, program: Program, index: u32, name: &str) {
            HasContext::bind_attrib_location(self, program.into(), index, name)
        }
        unsafe fn bind_buffer(&self, target: u32, buffer: Option<Buffer>) {
            HasContext::bind_buffer(self, target, buffer.map(Into::into))
        }
        unsafe fn bind_framebuffer(&self, target: u32, framebuffer: Option<Framebuffer>) {
            HasContext::bind_framebuffer(self, target, framebuffer.map(Into::into))
        }
        unsafe fn bind_renderbuffer(&self, target: u32, renderbuffer: Option<Renderbuffer>) {
            HasContext::bind_renderbuffer(self, target, renderbuffer.map(Into::into))
        }
        unsafe fn bind_texture(&self, target: u32, texture: Option<Texture>) {
            HasContext::bind_texture(self, target, texture.map(Into::into))
        }
        unsafe fn bind_vertex_array(&self, vertex_array: Option<VertexArray>) {
            HasContext::bind_vertex_array(self, vertex_array.map(Into::into))
        }
        unsafe fn blend_func(&self, src: u32, dst: u32) {
            HasContext::blend_func(self, src, dst)
        }
        unsafe fn blit_framebuffer(
            &self,
            src_x0: i32,
            src_y0: i32,
            src_x1: i32,
            src_y1: i32,
            dst_x0: i32,
            dst_y0: i32,
            dst_x1: i32,
            dst_y1: i32,
            mask: u32,
            filter: u32,
        ) {
            HasContext::blit_framebuffer(
                self, src_x0, src_y0, src_x1, src_y1, dst_x0, dst_y0, dst_x1, dst_y1, mask, filter,
            )
        }
        unsafe fn buffer_data_u8_slice(&self, target: u32, data: &[u8], usage: u32) {
            HasContext::buffer_data_u8_slice(self, target, data, usage)
        }
        unsafe fn check_framebuffer_status(&self, target: u32) -> u32 {
            HasContext::check_framebuffer_status(self, target)
        }
        unsafe fn clear(&self, mask: u32) {
            HasContext::clear(self, mask)
        }
        unsafe fn clear_color(&self, red: f32, green: f32, blue: f32, alpha: f32) {
            HasContext::clear_color(self, red, green, blue, alpha)
        }
        unsafe fn clear_depth_f32(&self, depth: f32) {
            HasContext::clear_depth_f32(self, depth)
        }
        unsafe fn compile_shader(&self, shader: Shader) {
            HasContext::compile_shader(self, shader.into())
        }
        unsafe fn create_buffer(&self) -> Result<Buffer, String> {
            HasContext::create_buffer(self).map(Into::into)
        }
        unsafe fn create_framebuffer(&self) -> Result<Framebuffer, String> {
            HasContext::create_framebuffer(self).map(Into::into)
        }
        unsafe fn create_program(&self) -> Result<Program, String> {
            HasContext::create_program(self).map(Into::into)
        }
        unsafe fn create_renderbuffer(&self) -> Result<Renderbuffer, String> {
            HasContext::create_renderbuffer(self).map(Into::into)
        }
        unsafe fn create_shader(&self, shader_type: u32) -> Result<Shader, String> {
            HasContext::create_shader(self, shader_type).map(Into::into)
        }
        unsafe fn create_texture(&self) -> Result<Texture, String> {
            HasContext::create_texture(self).map(Into::into)
        }
        unsafe fn create_vertex_array(&self) -> Result<VertexArray, String> {
            HasContext::create_vertex_array(self).map(Into::into)
        }
        unsafe fn delete_buffer(&self, buffer: Buffer) {
            HasContext::delete_buffer(self, buffer.into())
        }
        unsafe fn delete_framebuffer(&self, framebuffer: Framebuffer) {
            HasContext::delete_framebuffer(self, framebuffer.into())
        }
        unsafe fn delete_renderbuffer(&self, renderbuffer: Renderbuffer) {
            HasContext::delete_renderbuffer(self, renderbuffer.into())
        }
        unsafe fn delete_shader(&self, shader: Shader) {
            HasContext::delete_shader(self, shader.into())
        }
        unsafe fn delete_texture(&self, texture: Texture) {
            HasContext::delete_texture(self, texture.into())
        }
        unsafe fn delete_vertex_array(&self, vertex_array: VertexArray) {
            HasContext::delete_vertex_array(self, vertex_array.into())
        }
        unsafe fn depth_func(&self, func: u32) {
            HasContext::depth_func(self, func)
        }
        unsafe fn depth_mask(&self, value: bool) {
            HasContext::depth_mask(self, value)
        }
        unsafe fn detach_shader(&self, program: Program, shader: Shader) {
            HasContext::detach_shader(self, program.into(), shader.into())
        }
        unsafe fn disable(&self, parameter: u32) {
            HasContext::disable(self, parameter)
        }
        unsafe fn disable_vertex_attrib_array(&self, index: u32) {
            HasContext::disable_vertex_attrib_array(self, index)
        }
        unsafe fn draw_arrays(&self, mode: u32, first: i32, count: i32) {
            HasContext::draw_arrays(self, mode, first, count)
        }
        unsafe fn draw_arrays_instanced(
            &self,
            mode: u32,
            first: i32,
            count: i32,
            instance_count: i32,
        ) {
            HasContext::draw_arrays_instanced(self, mode, first, count, instance_count)
        }
        unsafe fn draw_buffers(&self, buffers: &[u32]) {
            HasContext::draw_buffers(self, buffers)
        }
        unsafe fn draw_elements(&self, mode: u32, count: i32, element_type: u32, offset: i32) {
            HasContext::draw_elements(self, mode, count, element_type, offset)
        }
        unsafe fn draw_elements_instanced(
            &self,
            mode: u32,
            count: i32,
            element_type: u32,
            offset: i32,
            instance_count: i32,
        ) {
            HasContext::draw_elements_instanced(
                self,
                mode,
                count,
                element_type,
                offset,
                instance_count,
            )
        }
        unsafe fn enable(&self, parameter: u32) {
            HasContext::enable(self, parameter)
        }
        unsafe fn enable_vertex_attrib_array(&self, index: u32) {
            HasContext::enable_vertex_attrib_array(self, index)
        }
        unsafe fn framebuffer_renderbuffer(
            &self,
            target: u32,
            attachment: u32,
            renderbuffer_target: u32,
            renderbuffer: Option<Renderbuffer>,
        ) {
            HasContext::framebuffer_renderbuffer(
                self,
                target,
                attachment,
                renderbuffer_target,
                renderbuffer.map(Into::into),
            )
        }
        unsafe fn framebuffer_texture_2d(
            &self,
            target: u32,
            attachment: u32,
            texture_target: u32,
            texture: Option<Texture>,
            level: i32,
        ) {
            HasContext::framebuffer_texture_2d(
                self,
                target,
                attachment,
                texture_target,
                texture.map(Into::into),
                level,
            )
        }
        unsafe fn get_error(&self) -> u32 {
            HasContext::get_error(self)
        }
        unsafe fn get_parameter_i32(&self, parameter: u32) -> i32 {
            HasContext::get_parameter_i32(self, parameter)
        }
        unsafe fn get_parameter_string(&self, parameter: u32) -> String {
            HasContext::get_parameter_string(self, parameter)
        }
        unsafe fn get_program_info_log(&self, program: Program) -> String {
            HasContext::get_program_info_log(self, program.into())
        }
        unsafe fn get_program_link_status(&self, program: Program) -> bool {
            HasContext::get_program_link_status(self, program.into())
        }
        unsafe fn get_shader_compile_status(&self, shader: Shader) -> bool {
            HasContext::get_shader_compile_status(self, shader.into())
        }
        unsafe fn get_shader_info_log(&self, shader: Shader) -> String {
            HasContext::get_shader_info_log(self, shader.into())
        }
        unsafe fn get_uniform_location(
            &self,
            program: Program,
            name: &str,
        ) -> Option<UniformLocation> {
            HasContext::get_uniform_location(self, program.into(), name)
                .map(|l| UniformLocation(l.0))
        }
        unsafe fn link_program(&self, program: Program) {
            HasContext::link_program(self, program.into())
        }
        unsafe fn pixel_store_i32(&self, parameter: u32, value: i32) {
            HasContext::pixel_store_i32(self, parameter, value)
        }
        unsafe fn read_buffer(&self, src: u32) {
            HasContext::read_buffer(self, src)
        }
        unsafe fn read_pixels(
            &self,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            format: u32,
            gltype: u32,
            pixels: PixelPackData,
        ) {
            let PixelPackData::Slice(s) = pixels;
            HasContext::read_pixels(
                self,
                x,
                y,
                width,
                height,
                format,
                gltype,
                glow::PixelPackData::Slice(s),
            )
        }
        unsafe fn renderbuffer_storage(
            &self,
            target: u32,
            internal_format: u32,
            width: i32,
            height: i32,
        ) {
            HasContext::renderbuffer_storage(self, target, internal_format, width, height)
        }
        unsafe fn renderbuffer_storage_multisample(
            &self,
            target: u32,
            samples: i32,
            internal_format: u32,
            width: i32,
            height: i32,
        ) {
            HasContext::renderbuffer_storage_multisample(
                self,
                target,
                samples,
                internal_format,
                width,
                height,
            )
        }
        unsafe fn scissor(&self, x: i32, y: i32, width: i32, height: i32) {
            HasContext::scissor(self, x, y, width, height)
        }
        unsafe fn shader_source(&self, shader: Shader, source: &str) {
            HasContext::shader_source(self, shader.into(), source)
        }
        unsafe fn tex_image_2d(
            &self,
            target: u32,
            level: i32,
            internal_format: i32,
            width: i32,
            height: i32,
            border: i32,
            format: u32,
            ty: u32,
            pixels: PixelUnpackData,
        ) {
            HasContext::tex_image_2d(
                self,
                target,
                level,
                internal_format,
                width,
                height,
                border,
                format,
                ty,
                unpack(pixels),
            )
        }
        unsafe fn tex_parameter_i32(&self, target: u32, parameter: u32, value: i32) {
            HasContext::tex_parameter_i32(self, target, parameter, value)
        }
        unsafe fn tex_sub_image_2d(
            &self,
            target: u32,
            level: i32,
            x_offset: i32,
            y_offset: i32,
            width: i32,
            height: i32,
            format: u32,
            ty: u32,
            pixels: PixelUnpackData,
        ) {
            HasContext::tex_sub_image_2d(
                self,
                target,
                level,
                x_offset,
                y_offset,
                width,
                height,
                format,
                ty,
                unpack(pixels),
            )
        }
        unsafe fn uniform_1_f32(&self, location: Option<&UniformLocation>, x: f32) {
            HasContext::uniform_1_f32(self, loc(location).as_ref(), x)
        }
        unsafe fn uniform_1_f32_slice(&self, location: Option<&UniformLocation>, v: &[f32]) {
            HasContext::uniform_1_f32_slice(self, loc(location).as_ref(), v)
        }
        unsafe fn uniform_1_i32(&self, location: Option<&UniformLocation>, x: i32) {
            HasContext::uniform_1_i32(self, loc(location).as_ref(), x)
        }
        unsafe fn uniform_2_f32(&self, location: Option<&UniformLocation>, x: f32, y: f32) {
            HasContext::uniform_2_f32(self, loc(location).as_ref(), x, y)
        }
        unsafe fn uniform_2_i32(&self, location: Option<&UniformLocation>, x: i32, y: i32) {
            HasContext::uniform_2_i32(self, loc(location).as_ref(), x, y)
        }
        unsafe fn uniform_3_f32(&self, location: Option<&UniformLocation>, x: f32, y: f32, z: f32) {
            HasContext::uniform_3_f32(self, loc(location).as_ref(), x, y, z)
        }
        unsafe fn uniform_3_f32_slice(&self, location: Option<&UniformLocation>, v: &[f32]) {
            HasContext::uniform_3_f32_slice(self, loc(location).as_ref(), v)
        }
        unsafe fn uniform_4_f32(
            &self,
            location: Option<&UniformLocation>,
            x: f32,
            y: f32,
            z: f32,
            w: f32,
        ) {
            HasContext::uniform_4_f32(self, loc(location).as_ref(), x, y, z, w)
        }
        unsafe fn uniform_matrix_3_f32_slice(
            &self,
            location: Option<&UniformLocation>,
            transpose: bool,
            v: &[f32],
        ) {
            HasContext::uniform_matrix_3_f32_slice(self, loc(location).as_ref(), transpose, v)
        }
        unsafe fn uniform_matrix_4_f32_slice(
            &self,
            location: Option<&UniformLocation>,
            transpose: bool,
            v: &[f32],
        ) {
            HasContext::uniform_matrix_4_f32_slice(self, loc(location).as_ref(), transpose, v)
        }
        unsafe fn use_program(&self, program: Option<Program>) {
            HasContext::use_program(self, program.map(Into::into))
        }
        unsafe fn vertex_attrib_divisor(&self, index: u32, divisor: u32) {
            HasContext::vertex_attrib_divisor(self, index, divisor)
        }
        unsafe fn vertex_attrib_pointer_f32(
            &self,
            index: u32,
            size: i32,
            data_type: u32,
            normalized: bool,
            stride: i32,
            offset: i32,
        ) {
            HasContext::vertex_attrib_pointer_f32(
                self, index, size, data_type, normalized, stride, offset,
            )
        }
        unsafe fn vertex_attrib_pointer_i32(
            &self,
            index: u32,
            size: i32,
            data_type: u32,
            stride: i32,
            offset: i32,
        ) {
            HasContext::vertex_attrib_pointer_i32(self, index, size, data_type, stride, offset)
        }
        unsafe fn viewport(&self, x: i32, y: i32, width: i32, height: i32) {
            HasContext::viewport(self, x, y, width, height)
        }
    }
}

/// A stopwatch for the GL path's statistics (`vy_render::gl::GlStats`,
/// `vy_render::FrameInfo`): `std::time::Instant` where there is one, and
/// none in the web view's core, where `wasm32-unknown-unknown` has no
/// clock (`Instant::now` panics there): every reading is then zero.
pub struct Stopwatch(#[cfg(not(target_arch = "wasm32"))] std::time::Instant);

impl Stopwatch {
    pub fn start() -> Stopwatch {
        Stopwatch(
            #[cfg(not(target_arch = "wasm32"))]
            std::time::Instant::now(),
        )
    }

    pub fn elapsed(&self) -> std::time::Duration {
        #[cfg(not(target_arch = "wasm32"))]
        return self.0.elapsed();
        #[cfg(target_arch = "wasm32")]
        std::time::Duration::ZERO
    }
}

#[cfg(all(test, feature = "gl"))]
mod tests {
    /// docs/webb/W3.md: the interface is `glow`'s, constant for constant.
    #[test]
    fn w3_the_constants_are_glows() {
        let glows: &[(&str, u32)] = &[
            ("ARRAY_BUFFER", glow::ARRAY_BUFFER),
            ("BLEND", glow::BLEND),
            ("CLAMP_TO_EDGE", glow::CLAMP_TO_EDGE),
            ("COLOR_ATTACHMENT0", glow::COLOR_ATTACHMENT0),
            ("COLOR_BUFFER_BIT", glow::COLOR_BUFFER_BIT),
            ("COMPARE_REF_TO_TEXTURE", glow::COMPARE_REF_TO_TEXTURE),
            ("CULL_FACE", glow::CULL_FACE),
            ("DEPTH_ATTACHMENT", glow::DEPTH_ATTACHMENT),
            ("DEPTH_BUFFER_BIT", glow::DEPTH_BUFFER_BIT),
            ("DEPTH_COMPONENT", glow::DEPTH_COMPONENT),
            ("DEPTH_COMPONENT24", glow::DEPTH_COMPONENT24),
            ("DEPTH_COMPONENT32F", glow::DEPTH_COMPONENT32F),
            ("DEPTH_TEST", glow::DEPTH_TEST),
            ("DRAW_FRAMEBUFFER", glow::DRAW_FRAMEBUFFER),
            ("ELEMENT_ARRAY_BUFFER", glow::ELEMENT_ARRAY_BUFFER),
            ("FLOAT", glow::FLOAT),
            ("FRAGMENT_SHADER", glow::FRAGMENT_SHADER),
            ("FRAMEBUFFER", glow::FRAMEBUFFER),
            ("FRAMEBUFFER_COMPLETE", glow::FRAMEBUFFER_COMPLETE),
            ("HALF_FLOAT", glow::HALF_FLOAT),
            ("INT", glow::INT),
            ("LEQUAL", glow::LEQUAL),
            ("LESS", glow::LESS),
            ("ALWAYS", glow::ALWAYS),
            ("BYTE", glow::BYTE),
            ("LINEAR", glow::LINEAR),
            ("LINEAR_MIPMAP_LINEAR", glow::LINEAR_MIPMAP_LINEAR),
            ("MAX_TEXTURE_SIZE", glow::MAX_TEXTURE_SIZE),
            ("NEAREST", glow::NEAREST),
            ("NONE", glow::NONE),
            ("NO_ERROR", glow::NO_ERROR),
            ("ONE", glow::ONE),
            ("ONE_MINUS_SRC_ALPHA", glow::ONE_MINUS_SRC_ALPHA),
            ("PACK_ALIGNMENT", glow::PACK_ALIGNMENT),
            ("R16F", glow::R16F),
            ("R32F", glow::R32F),
            ("R8", glow::R8),
            ("READ_FRAMEBUFFER", glow::READ_FRAMEBUFFER),
            ("RED", glow::RED),
            ("RENDERBUFFER", glow::RENDERBUFFER),
            ("RENDERER", glow::RENDERER),
            ("REPEAT", glow::REPEAT),
            ("RGBA", glow::RGBA),
            ("RGBA16F", glow::RGBA16F),
            ("RGBA32F", glow::RGBA32F),
            ("RGBA32I", glow::RGBA32I),
            ("RGBA8", glow::RGBA8),
            ("RGBA_INTEGER", glow::RGBA_INTEGER),
            ("SCISSOR_TEST", glow::SCISSOR_TEST),
            ("SHORT", glow::SHORT),
            ("SRGB8_ALPHA8", glow::SRGB8_ALPHA8),
            ("STATIC_DRAW", glow::STATIC_DRAW),
            ("STREAM_DRAW", glow::STREAM_DRAW),
            ("TEXTURE0", glow::TEXTURE0),
            ("TEXTURE1", glow::TEXTURE1),
            ("TEXTURE2", glow::TEXTURE2),
            ("TEXTURE3", glow::TEXTURE3),
            ("TEXTURE6", glow::TEXTURE6),
            ("TEXTURE_2D", glow::TEXTURE_2D),
            ("TEXTURE_COMPARE_FUNC", glow::TEXTURE_COMPARE_FUNC),
            ("TEXTURE_COMPARE_MODE", glow::TEXTURE_COMPARE_MODE),
            ("TEXTURE_MAG_FILTER", glow::TEXTURE_MAG_FILTER),
            ("TEXTURE_MAX_LEVEL", glow::TEXTURE_MAX_LEVEL),
            ("TEXTURE_MIN_FILTER", glow::TEXTURE_MIN_FILTER),
            ("TEXTURE_WRAP_S", glow::TEXTURE_WRAP_S),
            ("TEXTURE_WRAP_T", glow::TEXTURE_WRAP_T),
            ("TRIANGLES", glow::TRIANGLES),
            ("TRIANGLE_STRIP", glow::TRIANGLE_STRIP),
            ("UNPACK_ALIGNMENT", glow::UNPACK_ALIGNMENT),
            ("UNPACK_ROW_LENGTH", glow::UNPACK_ROW_LENGTH),
            ("UNSIGNED_BYTE", glow::UNSIGNED_BYTE),
            ("UNSIGNED_INT", glow::UNSIGNED_INT),
            ("UNSIGNED_SHORT", glow::UNSIGNED_SHORT),
            ("VERSION", glow::VERSION),
            ("VERTEX_SHADER", glow::VERTEX_SHADER),
        ];
        assert_eq!(super::ALL, glows);
    }

    /// The GPU path reaches GL through the interface alone: none of its
    /// files names `glow`, which the web view's core does not have.
    #[test]
    fn w3_the_gpu_path_names_only_the_interface() {
        for (file, src) in [
            ("gl.rs", include_str!("../../vy-render/src/gl.rs")),
            ("gl3d.rs", include_str!("../../vy-render/src/gl3d.rs")),
            (
                "renderer.rs",
                include_str!("../../vy-render/src/renderer.rs"),
            ),
        ] {
            assert!(!src.contains(concat!("glow", "::")), "{file} names glow");
        }
    }
}

#[cfg(test)]
mod culled_tests {
    use super::{footprint, halves, there};

    /// What is outside what is drawn is left out, and never what may touch
    /// it: a ball is there until all of it is behind one of the sides.
    #[test]
    fn what_no_pass_can_see_is_left_out() {
        let id = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        // From -1 to 1 along x, and along z from 2 on, twice as large there.
        let all = halves(
            &id,
            &[
                [1.0, 0.0, 0.0, 1.0],
                [-1.0, 0.0, 0.0, 1.0],
                [0.0, 0.0, 2.0, -4.0],
            ],
        );
        assert!(there(&all, ([1.9, 50.0, 3.0], 1.0)));
        assert!(!there(&all, ([2.1, 50.0, 3.0], 1.0)));
        assert!(!there(&all, ([-2.1, 0.0, 3.0], 1.0)));
        assert!(there(&all, ([0.0, 0.0, 1.1], 1.0)));
        assert!(!there(&all, ([0.0, 0.0, 0.9], 1.0)));
        assert!(there(&all, ([f32::NAN, 0.0, 0.0], 1.0)));
    }

    /// Every point that an eye sees, and that is as deep as a map, lies within
    /// the polygon round them there; what is well behind the eye does not.
    #[test]
    fn a_footprint_holds_what_is_seen() {
        let mut at = 7u32;
        let mut dice = |most: f32| {
            at = at.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((at >> 8) as f32 / (1 << 23) as f32 - 1.0) * most
        };
        let turned = |a: f32, b: f32| {
            let ((s, c), (t, d)) = (a.sin_cos(), b.sin_cos());
            [[c, 0.0, s], [s * t, d, -c * t], [-s * d, t, c * d]]
        };
        let (mut within, mut behind, mut out) = (0, 0, 0);
        for _ in 0..200 {
            let eye: [f32; 3] = [dice(20.0), dice(5.0), dice(20.0)];
            let rows = turned(dice(3.1), dice(1.0));
            let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            let mut view = [0.0; 12];
            for (k, r) in rows.iter().enumerate() {
                view[4 * k..4 * k + 3].copy_from_slice(r);
                view[4 * k + 3] = -dot(*r, eye);
            }
            let sun = turned(dice(3.1), dice(1.4));
            let map: [[f32; 4]; 3] = core::array::from_fn(|k| {
                let size = if k == 2 { 60.0 } else { 17.0 };
                let [a, b, c] = sun[k].map(|v| v / size);
                [a, b, c, dice(0.5)]
            });
            let window = [[-0.9, 0.9], [-0.5, 0.4]];
            let round = footprint(&view, window, &map, 0.01).expect("it says");
            let inside = |p: [f32; 2]| {
                (0..round.len()).all(|k| {
                    let (a, b) = (round[k], round[(k + 1) % round.len()]);
                    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) >= 0.0
                })
            };
            assert!(round.len() <= 48);
            for _ in 0..200 {
                let deep = dice(40.0);
                let c = [dice(0.9) * deep, (dice(0.45) - 0.05) * deep, deep];
                let p: [f32; 3] = core::array::from_fn(|k| {
                    eye[k] + c[0] * rows[0][k] + c[1] * rows[1][k] + c[2] * rows[2][k]
                });
                let q = map.map(|r| dot([r[0], r[1], r[2]], p) + r[3]);
                if q.iter().any(|v| v.abs() > 1.0) {
                    continue;
                }
                if deep >= 0.0 {
                    assert!(!round.is_empty() && inside([q[0], q[1]]), "{q:?} {round:?}");
                    within += 1;
                } else if round.is_empty() || !inside([q[0], q[1]]) {
                    out += 1;
                } else {
                    behind += 1;
                }
            }
        }
        assert!(within > 2000 && out > behind, "{within} {out} {behind}");
        let askew = [1.0, 0.5, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        assert_eq!(
            footprint(&askew, [[-1.0, 1.0]; 2], &[[0.0; 4]; 3], 0.0),
            None
        );
    }
}
