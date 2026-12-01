//! The 3D layer of docs/3d-lager, in OpenGL 3.3 core: the shaders of
//! `tools/koncept3d/shaders` (the facit was drawn with the same files), a
//! 2048 x 2048 shadow map reaching 80 either way along the sun, a depth
//! buffer seeing from 0.3 to 900, both sides of every triangle, 4 x
//! multisampling, and images whose smaller sizes are made here. Nothing else
//! is switched on; an unlit draw casts no shadow.

use glow::HasContext;

use crate::scene::{Camera, Scene, CASTS, FIGURE, RECEIVES, UNLIT};

const SHADOW_SIZE: i32 = 2048;
const NEAR: f32 = 0.3;
const FAR: f32 = 900.0;
/// How far along the sun the shadow map reaches either side of its centre.
const REACH: f64 = 80.0;

const LAYER_VERT: &str = include_str!("../../shaders/lager.vert");
const LAYER_FRAG: &str = include_str!("../../shaders/lager.frag");
const SHADOW_VERT: &str = include_str!("../../shaders/skugga.vert");
const SHADOW_FRAG: &str = include_str!("../../shaders/skugga.frag");

/// Where the eye is for one frame, and how far the figure has turned.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub camera: Camera,
    pub turn: f32,
}

struct GpuDraw {
    vao: glow::VertexArray,
    count: i32,
    matrix: [f32; 12],
    image: Option<usize>,
    tint: [f32; 3],
    gloss: f32,
    flags: u32,
}

/// Where a frame is drawn: a multisampled colour and depth buffer, and the
/// plain one it is resolved into and read from.
pub struct Target {
    pub width: i32,
    pub height: i32,
    msaa: glow::Framebuffer,
    pub resolved: glow::Framebuffer,
    buffers: [glow::Renderbuffer; 3],
}

pub struct Layer {
    program: glow::Program,
    shadow_program: glow::Program,
    draws: Vec<GpuDraw>,
    images: Vec<glow::Texture>,
    shadow_map: glow::Texture,
    shadow_fbo: glow::Framebuffer,
    light: [f32; 16],
}

unsafe fn compile(gl: &glow::Context, vert: &str, frag: &str) -> Result<glow::Program, String> {
    let program = gl.create_program()?;
    for (kind, source) in [(glow::VERTEX_SHADER, vert), (glow::FRAGMENT_SHADER, frag)] {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            return Err(format!("shader: {}", gl.get_shader_info_log(shader)));
        }
        gl.attach_shader(program, shader);
    }
    for (i, name) in ["in_pos", "in_norm", "in_uv", "in_col"].iter().enumerate() {
        gl.bind_attrib_location(program, i as u32, name);
    }
    gl.link_program(program);
    if !gl.get_program_link_status(program) {
        return Err(format!("link: {}", gl.get_program_info_log(program)));
    }
    Ok(program)
}

/// Rule 2: an image and its smaller sizes down to 1 x 1, made here and not
/// by the driver: each pixel the mean of 2 x 2 in the size above, rounded
/// half up (`modeller.mip_levels` makes the facit's the same way).
fn mip_levels(side: u32, rgb: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let mut out = vec![(side, rgb.to_vec())];
    while out.last().unwrap().0 > 1 {
        let (s, prev) = out.last().unwrap();
        let (s, h) = (*s as usize, *s as usize / 2);
        let mut next = vec![0u8; h * h * 3];
        for y in 0..h {
            for x in 0..h {
                for c in 0..3 {
                    let at = |yy: usize, xx: usize| u16::from(prev[(yy * s + xx) * 3 + c]);
                    let sum = at(2 * y, 2 * x)
                        + at(2 * y + 1, 2 * x)
                        + at(2 * y, 2 * x + 1)
                        + at(2 * y + 1, 2 * x + 1);
                    next[(y * h + x) * 3 + c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        out.push((h as u32, next));
    }
    out
}

/// A row-major 4 x 4 matrix as GL wants it, column by column.
fn columns(m: [[f32; 4]; 4]) -> [f32; 16] {
    let mut out = [0.0; 16];
    for (c, col) in out.chunks_exact_mut(4).enumerate() {
        for (r, v) in col.iter_mut().enumerate() {
            *v = m[r][c];
        }
    }
    out
}

fn mul3(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    for (r, row) in out.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    out
}

/// World to eye, as `rendera.py` makes it: turned by `yaw`, then tilted.
pub fn view_matrix(cam: &Camera) -> [f32; 16] {
    let (sin, cos) = (cam.tilt[0], cam.tilt[1]);
    let (ys, yc) = (cam.yaw.sin(), cam.yaw.cos());
    let tilt = [[1.0, 0.0, 0.0], [0.0, cos, sin], [0.0, -sin, cos]];
    let yaw = [[yc, 0.0, -ys], [0.0, 1.0, 0.0], [ys, 0.0, yc]];
    let r = mul3(tilt, yaw);
    let mut m = [[0.0f32; 4]; 4];
    for i in 0..3 {
        m[i][..3].copy_from_slice(&r[i]);
        m[i][3] = -(0..3).map(|k| r[i][k] * cam.eye[k]).sum::<f32>();
    }
    m[3][3] = 1.0;
    columns(m)
}

/// Eye to clip: Hopp's focal length and centre, in pixels of `width` x `height`
/// (the facit's are 1280 x 800; a larger target scales both).
pub fn projection(scene: &Scene, width: i32, height: i32) -> [f32; 16] {
    let k = height as f32 / scene.size.1 as f32;
    let (w, h) = (width as f32, height as f32);
    let (f, cx, cy) = (scene.focal * k, scene.centre[0] * k, scene.centre[1] * k);
    columns([
        [2.0 * f / w, 0.0, 2.0 * cx / w - 1.0, 0.0],
        [0.0, 2.0 * f / h, 1.0 - 2.0 * cy / h, 0.0],
        [
            0.0,
            0.0,
            (FAR + NEAR) / (FAR - NEAR),
            -2.0 * FAR * NEAR / (FAR - NEAR),
        ],
        [0.0, 0.0, 1.0, 0.0],
    ])
}

/// World to the shadow map's [-1, 1]: square to the sun, over the shadow
/// area (worked out in f64, as `rendera.py` does).
fn light_matrix(scene: &Scene) -> [f32; 16] {
    let norm = |v: [f64; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / l, v[1] / l, v[2] / l]
    };
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let l = norm(scene.sun_dir.map(f64::from));
    let fwd = [-l[0], -l[1], -l[2]];
    let right = norm(cross(fwd, [0.0, 1.0, 0.0]));
    let up = cross(right, fwd);
    let c = scene.shadow_centre.map(f64::from);
    let r = f64::from(scene.shadow_radius);
    let row = |v: [f64; 3], s: f64| {
        [
            (v[0] / s) as f32,
            (v[1] / s) as f32,
            (v[2] / s) as f32,
            (-dot(v, c) / s) as f32,
        ]
    };
    columns([
        row(right, r),
        row(up, r),
        row(fwd, REACH),
        [0.0, 0.0, 0.0, 1.0],
    ])
}

/// A draw's matrix: as the scene gives it, or for a part of the figure,
/// turned `turn` about the figure's foot.
fn model(scene: &Scene, d: &GpuDraw, turn: f32) -> [[f32; 4]; 4] {
    let m = &d.matrix;
    let mut out = [
        [m[0], m[1], m[2], m[3]],
        [m[4], m[5], m[6], m[7]],
        [m[8], m[9], m[10], m[11]],
        [0.0, 0.0, 0.0, 1.0],
    ];
    if d.flags & FIGURE != 0 {
        let (s, c) = (turn.sin(), turn.cos());
        let p = scene.figure;
        out = [
            [c, 0.0, s, p[0]],
            [0.0, 1.0, 0.0, p[1]],
            [-s, 0.0, c, p[2]],
            [0.0, 0.0, 0.0, 1.0],
        ];
    }
    out
}

/// The inverse transpose of the upper 3 x 3 of `m`, column by column.
fn normal_matrix(m: [[f32; 4]; 4]) -> [f32; 9] {
    let a = |r: usize, c: usize| f64::from(m[r][c]);
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1))
        - a(0, 1) * (a(1, 0) * a(2, 2) - a(1, 2) * a(2, 0))
        + a(0, 2) * (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0));
    // cofactor(r, c) / det is the inverse transpose's (r, c)
    let cof = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        a(r1, c1) * a(r2, c2) - a(r1, c2) * a(r2, c1)
    };
    let mut out = [0.0; 9];
    for c in 0..3 {
        for r in 0..3 {
            out[c * 3 + r] = (cof(r, c) / det) as f32;
        }
    }
    out
}

impl Target {
    pub unsafe fn new(gl: &glow::Context, width: i32, height: i32) -> Result<Self, String> {
        let color = gl.create_renderbuffer()?;
        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(color));
        gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, 4, glow::RGBA8, width, height);
        let depth = gl.create_renderbuffer()?;
        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(depth));
        gl.renderbuffer_storage_multisample(
            glow::RENDERBUFFER,
            4,
            glow::DEPTH_COMPONENT24,
            width,
            height,
        );
        let msaa = gl.create_framebuffer()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(msaa));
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
        if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
            return Err("the GPU has no 4 x multisampled RGBA8 framebuffer".into());
        }
        let plain = gl.create_renderbuffer()?;
        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(plain));
        gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, width, height);
        let resolved = gl.create_framebuffer()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(resolved));
        gl.framebuffer_renderbuffer(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::RENDERBUFFER,
            Some(plain),
        );
        if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
            return Err("no RGBA8 framebuffer".into());
        }
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        Ok(Self {
            width,
            height,
            msaa,
            resolved,
            buffers: [color, depth, plain],
        })
    }

    pub unsafe fn delete(self, gl: &glow::Context) {
        gl.delete_framebuffer(self.msaa);
        gl.delete_framebuffer(self.resolved);
        for b in self.buffers {
            gl.delete_renderbuffer(b);
        }
    }

    /// The resolved frame, top row first, RGB.
    pub unsafe fn read(&self, gl: &glow::Context) -> Vec<u8> {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut rgba = vec![0u8; w * h * 4];
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.resolved));
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
        gl.read_pixels(
            0,
            0,
            w as i32,
            h as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(Some(&mut rgba)),
        );
        let mut rgb = Vec::with_capacity(w * h * 3);
        for row in (0..h).rev() {
            for px in rgba[row * w * 4..(row + 1) * w * 4].chunks_exact(4) {
                rgb.extend_from_slice(&px[..3]);
            }
        }
        rgb
    }
}

impl Layer {
    pub unsafe fn new(gl: &glow::Context, scene: &Scene) -> Result<Self, String> {
        let program = compile(gl, LAYER_VERT, LAYER_FRAG)?;
        let shadow_program = compile(gl, SHADOW_VERT, SHADOW_FRAG)?;
        let mut images = Vec::new();
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        for img in &scene.images {
            let t = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            for (level, (side, rgb)) in mip_levels(img.side, &img.rgb).iter().enumerate() {
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    level as i32,
                    glow::RGB8 as i32,
                    *side as i32,
                    *side as i32,
                    0,
                    glow::RGB,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(rgb)),
                );
            }
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR_MIPMAP_LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::REPEAT as i32);
            images.push(t);
        }
        let mut draws = Vec::new();
        for d in &scene.draws {
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let vbo = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let bytes: Vec<u8> = d.vertices.iter().flat_map(|v| v.to_le_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
            let ibo = gl.create_buffer()?;
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
            let bytes: Vec<u8> = d.indices.iter().flat_map(|v| v.to_le_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
            for (i, (size, offset)) in [(3, 0), (3, 12), (2, 24), (4, 32)].into_iter().enumerate() {
                gl.enable_vertex_attrib_array(i as u32);
                gl.vertex_attrib_pointer_f32(i as u32, size, glow::FLOAT, false, 48, offset);
            }
            gl.bind_vertex_array(None);
            draws.push(GpuDraw {
                vao,
                count: d.indices.len() as i32,
                matrix: d.matrix,
                image: d.image,
                tint: d.tint,
                gloss: d.gloss,
                flags: d.flags,
            });
        }
        let shadow_map = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(shadow_map));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::DEPTH_COMPONENT24 as i32,
            SHADOW_SIZE,
            SHADOW_SIZE,
            0,
            glow::DEPTH_COMPONENT,
            glow::UNSIGNED_INT,
            glow::PixelUnpackData::Slice(None),
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::NEAREST as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::NEAREST as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_COMPARE_MODE,
            glow::NONE as i32,
        );
        let shadow_fbo = gl.create_framebuffer()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(shadow_fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::DEPTH_ATTACHMENT,
            glow::TEXTURE_2D,
            Some(shadow_map),
            0,
        );
        gl.draw_buffer(glow::NONE);
        gl.read_buffer(glow::NONE);
        if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
            return Err("no 24-bit depth texture for the shadow map".into());
        }
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        Ok(Self {
            program,
            shadow_program,
            draws,
            images,
            shadow_map,
            shadow_fbo,
            light: light_matrix(scene),
        })
    }

    /// One frame into `target`: the shadow map, the frame, and its resolve.
    pub unsafe fn draw(&self, gl: &glow::Context, scene: &Scene, target: &Target, view: &View) {
        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LESS);
        gl.disable(glow::CULL_FACE);
        gl.disable(glow::BLEND);
        // Rule 8: the sun's shadow map.
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.shadow_fbo));
        gl.viewport(0, 0, SHADOW_SIZE, SHADOW_SIZE);
        gl.clear_depth_f32(1.0);
        gl.clear(glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.shadow_program));
        let at = |p: glow::Program, name: &str| gl.get_uniform_location(p, name);
        gl.uniform_matrix_4_f32_slice(
            at(self.shadow_program, "u_light").as_ref(),
            false,
            &self.light,
        );
        let model_at = at(self.shadow_program, "u_model");
        for d in self
            .draws
            .iter()
            .filter(|d| d.flags & CASTS != 0 && d.flags & UNLIT == 0)
        {
            gl.uniform_matrix_4_f32_slice(
                model_at.as_ref(),
                false,
                &columns(model(scene, d, view.turn)),
            );
            gl.bind_vertex_array(Some(d.vao));
            gl.draw_elements(glow::TRIANGLES, d.count, glow::UNSIGNED_INT, 0);
        }
        // The frame, 4 x multisampled.
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.msaa));
        gl.viewport(0, 0, target.width, target.height);
        let c = scene.clear;
        gl.clear_color(c[0], c[1], c[2], 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        let p = self.program;
        gl.use_program(Some(p));
        let v3 = |name: &str, v: [f32; 3]| gl.uniform_3_f32(at(p, name).as_ref(), v[0], v[1], v[2]);
        gl.uniform_matrix_4_f32_slice(at(p, "u_view").as_ref(), false, &view_matrix(&view.camera));
        gl.uniform_matrix_4_f32_slice(
            at(p, "u_proj").as_ref(),
            false,
            &projection(scene, target.width, target.height),
        );
        gl.uniform_matrix_4_f32_slice(at(p, "u_light").as_ref(), false, &self.light);
        let l = scene.sun_dir.map(f64::from);
        let len = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        v3("u_sun_dir", l.map(|x| (x / len) as f32));
        v3("u_sun", scene.sun);
        v3("u_sky", scene.sky);
        v3("u_ground", scene.ground);
        v3("u_eye", view.camera.eye);
        v3("u_fog", scene.fog_colour);
        gl.uniform_1_f32(at(p, "u_fog_start").as_ref(), scene.fog[0]);
        gl.uniform_1_f32(at(p, "u_fog_full").as_ref(), scene.fog[1]);
        gl.uniform_1_f32(at(p, "u_fog_most").as_ref(), scene.fog[2]);
        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.shadow_map));
        gl.uniform_1_i32(at(p, "u_shadow").as_ref(), 1);
        gl.uniform_1_i32(at(p, "u_tex").as_ref(), 0);
        gl.active_texture(glow::TEXTURE0);
        let (model_at, normal_at) = (at(p, "u_model"), at(p, "u_normal"));
        let (tint_at, gloss_at) = (at(p, "u_tint"), at(p, "u_gloss"));
        let (unlit_at, receive_at, has_tex_at) =
            (at(p, "u_unlit"), at(p, "u_receive"), at(p, "u_has_tex"));
        for d in &self.draws {
            let m = model(scene, d, view.turn);
            gl.uniform_matrix_4_f32_slice(model_at.as_ref(), false, &columns(m));
            gl.uniform_matrix_3_f32_slice(normal_at.as_ref(), false, &normal_matrix(m));
            gl.uniform_3_f32(tint_at.as_ref(), d.tint[0], d.tint[1], d.tint[2]);
            gl.uniform_1_f32(gloss_at.as_ref(), d.gloss);
            gl.uniform_1_i32(unlit_at.as_ref(), i32::from(d.flags & UNLIT != 0));
            gl.uniform_1_i32(receive_at.as_ref(), i32::from(d.flags & RECEIVES != 0));
            gl.uniform_1_i32(has_tex_at.as_ref(), i32::from(d.image.is_some()));
            if let Some(i) = d.image {
                gl.bind_texture(glow::TEXTURE_2D, Some(self.images[i]));
            }
            gl.bind_vertex_array(Some(d.vao));
            gl.draw_elements(glow::TRIANGLES, d.count, glow::UNSIGNED_INT, 0);
        }
        gl.bind_vertex_array(None);
        // The resolve.
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(target.msaa));
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(target.resolved));
        gl.blit_framebuffer(
            0,
            0,
            target.width,
            target.height,
            0,
            0,
            target.width,
            target.height,
            glow::COLOR_BUFFER_BIT,
            glow::NEAREST,
        );
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    }
}
