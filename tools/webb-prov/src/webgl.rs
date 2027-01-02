//! W3 of docs/webb: vy-render's GL interface (`vy_render::gles::Gl`) on
//! the browser's WebGL 2, so that the window's GPU path draws the page in
//! the web view (docs/webb/W3.md). Each call of the interface is one import
//! of the module `webgl`, of the same name, and the glue
//! (`web/vy-webb-gl.mjs`) makes the WebGL 2 call of that name: nothing is
//! queued or interpreted here or there.
//!
//! A handle is the number the glue gave the WebGL object, never 0; 0 is
//! "none". Bytes go as a pointer and a length in this module's memory,
//! which the glue reads and writes in place. Text comes back through a
//! buffer this module gives, as [`text`] says. Only on wasm32: there is no
//! WebGL anywhere else.

use std::cell::RefCell;
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU32, Ordering};
use vy_render::gles::{
    Buffer, Framebuffer, Gl, PixelPackData, PixelUnpackData, Program, Renderbuffer, Shader,
    Texture, UniformLocation, Version, VertexArray,
};

/// What `getError` says of a context that is lost, WebGL's own number.
const CONTEXT_LOST_WEBGL: u32 = 0x9242;
/// How many of the first questions for errors the browser is asked: the
/// setup's, and some of the first frames'.
const ERRORS_FIRST: u32 = 60;
/// Then one in the first of these, up to so many questions, as many as of
/// two hundred frames of three each: what a page draws first in 3D may be
/// what this browser cannot. And then one in the second, once in about five
/// seconds. Neither is divisible by three, so that each of a frame's comes up.
const ERRORS_EVERY: [u32; 2] = [49, 1009];
const ERRORS_SOON: u32 = 700;

#[link(wasm_import_module = "webgl")]
extern "C" {
    fn active_texture(unit: u32);
    fn attach_shader(program: u32, shader: u32);
    fn bind_attrib_location(program: u32, index: u32, name: *const u8, len: u32);
    fn bind_buffer(target: u32, buffer: u32);
    fn bind_framebuffer(target: u32, framebuffer: u32);
    fn bind_renderbuffer(target: u32, renderbuffer: u32);
    fn bind_texture(target: u32, texture: u32);
    fn bind_vertex_array(vertex_array: u32);
    fn blend_func(src: u32, dst: u32);
    #[allow(clippy::too_many_arguments)]
    fn blit_framebuffer(
        sx0: i32,
        sy0: i32,
        sx1: i32,
        sy1: i32,
        dx0: i32,
        dy0: i32,
        dx1: i32,
        dy1: i32,
        mask: u32,
        filter: u32,
    );
    fn buffer_data(target: u32, ptr: *const u8, len: u32, usage: u32);
    fn check_framebuffer_status(target: u32) -> u32;
    fn clear(mask: u32);
    fn clear_color(r: f32, g: f32, b: f32, a: f32);
    fn clear_depth(depth: f32);
    fn compile_shader(shader: u32);
    fn create_buffer() -> u32;
    fn create_framebuffer() -> u32;
    fn create_program() -> u32;
    fn create_renderbuffer() -> u32;
    fn create_shader(kind: u32) -> u32;
    fn create_texture() -> u32;
    fn create_vertex_array() -> u32;
    fn delete_buffer(buffer: u32);
    fn delete_framebuffer(framebuffer: u32);
    fn delete_renderbuffer(renderbuffer: u32);
    fn delete_shader(shader: u32);
    fn delete_texture(texture: u32);
    fn delete_vertex_array(vertex_array: u32);
    fn depth_func(func: u32);
    fn depth_mask(on: u32);
    fn detach_shader(program: u32, shader: u32);
    fn disable(cap: u32);
    fn disable_vertex_attrib_array(index: u32);
    fn draw_arrays(mode: u32, first: i32, count: i32);
    fn draw_arrays_instanced(mode: u32, first: i32, count: i32, instances: i32);
    fn draw_buffers(ptr: *const u32, count: u32);
    fn draw_elements(mode: u32, count: i32, kind: u32, offset: i32);
    fn draw_elements_instanced(mode: u32, count: i32, kind: u32, offset: i32, instances: i32);
    fn enable(cap: u32);
    fn enable_vertex_attrib_array(index: u32);
    fn framebuffer_renderbuffer(target: u32, attachment: u32, rb_target: u32, rb: u32);
    fn framebuffer_texture_2d(
        target: u32,
        attachment: u32,
        tex_target: u32,
        texture: u32,
        level: i32,
    );
    fn get_error() -> u32;
    fn is_context_lost() -> u32;
    fn get_parameter_i32(parameter: u32) -> i32;
    fn get_parameter_string(parameter: u32, dst: *mut u8, cap: u32) -> u32;
    fn get_program_info_log(program: u32, dst: *mut u8, cap: u32) -> u32;
    fn get_program_link_status(program: u32) -> u32;
    fn get_shader_compile_status(shader: u32) -> u32;
    fn get_shader_info_log(shader: u32, dst: *mut u8, cap: u32) -> u32;
    fn get_uniform_location(program: u32, name: *const u8, len: u32) -> u32;
    fn link_program(program: u32);
    fn pixel_store_i32(parameter: u32, value: i32);
    fn read_buffer(src: u32);
    #[allow(clippy::too_many_arguments)]
    fn read_pixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, ptr: *mut u8, len: u32);
    fn renderbuffer_storage(target: u32, format: u32, w: i32, h: i32);
    fn renderbuffer_storage_multisample(target: u32, samples: i32, format: u32, w: i32, h: i32);
    fn scissor(x: i32, y: i32, w: i32, h: i32);
    fn shader_source(shader: u32, ptr: *const u8, len: u32);
    #[allow(clippy::too_many_arguments)]
    fn tex_image_2d(
        target: u32,
        level: i32,
        internal: i32,
        w: i32,
        h: i32,
        border: i32,
        format: u32,
        kind: u32,
        ptr: *const u8,
        len: u32,
    );
    fn tex_parameter_i32(target: u32, parameter: u32, value: i32);
    #[allow(clippy::too_many_arguments)]
    fn tex_sub_image_2d(
        target: u32,
        level: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        format: u32,
        kind: u32,
        ptr: *const u8,
        len: u32,
    );
    fn uniform_1_f32(location: u32, x: f32);
    fn uniform_1_f32_slice(location: u32, ptr: *const f32, count: u32);
    fn uniform_1_i32(location: u32, x: i32);
    fn uniform_2_f32(location: u32, x: f32, y: f32);
    fn uniform_2_i32(location: u32, x: i32, y: i32);
    fn uniform_3_f32(location: u32, x: f32, y: f32, z: f32);
    fn uniform_3_f32_slice(location: u32, ptr: *const f32, count: u32);
    fn uniform_4_f32(location: u32, x: f32, y: f32, z: f32, w: f32);
    fn uniform_matrix_3_f32_slice(location: u32, transpose: u32, ptr: *const f32, count: u32);
    fn uniform_matrix_4_f32_slice(location: u32, transpose: u32, ptr: *const f32, count: u32);
    fn use_program(program: u32);
    fn vertex_attrib_divisor(index: u32, divisor: u32);
    fn vertex_attrib_pointer_f32(
        index: u32,
        size: i32,
        kind: u32,
        normalized: u32,
        stride: i32,
        offset: i32,
    );
    fn vertex_attrib_pointer_i32(index: u32, size: i32, kind: u32, stride: i32, offset: i32);
    fn viewport(x: i32, y: i32, w: i32, h: i32);
}

/// The browser's WebGL 2 context of the page's canvas, which the glue
/// made in the Worker (`openGl` in `web/vy-webb-gl.mjs`). WebGL 2 is
/// OpenGL ES 3.0.
pub struct WebGl;

thread_local! {
    /// Where each program has each of its uniforms. The glue gives no number
    /// twice, so a program made later is never mistaken for one that is gone.
    static PLACES: RefCell<HashMap<u32, HashMap<Box<str>, u32>>> = RefCell::default();
}

fn id(n: u32) -> Option<NonZeroU32> {
    NonZeroU32::new(n)
}

fn made<T>(n: u32, what: &str, wrap: fn(NonZeroU32) -> T) -> Result<T, String> {
    id(n)
        .map(wrap)
        .ok_or_else(|| format!("WebGL made no {what}"))
}

fn raw<T: Copy>(h: Option<T>, get: fn(T) -> NonZeroU32) -> u32 {
    h.map_or(0, |h| get(h).get())
}

fn location(l: Option<&UniformLocation>) -> u32 {
    l.map_or(0, |l| l.0)
}

fn bytes(p: &PixelUnpackData) -> (*const u8, u32) {
    match p {
        PixelUnpackData::Slice(Some(s)) => (s.as_ptr(), s.len() as u32),
        PixelUnpackData::Slice(None) => (std::ptr::null(), 0),
    }
}

/// Text the glue writes into `dst`, `cap` bytes at most, saying how long
/// it is: read again with room for all of it when it was longer.
fn text(read: impl Fn(*mut u8, u32) -> u32) -> String {
    let mut buf = vec![0u8; 256];
    loop {
        let n = read(buf.as_mut_ptr(), buf.len() as u32) as usize;
        if n <= buf.len() {
            buf.truncate(n);
            return String::from_utf8_lossy(&buf).into_owned();
        }
        buf.resize(n, 0);
    }
}

// SAFETY, for every method: each is an import of the glue that makes the
// WebGL 2 call of its name; pointers and lengths are of slices that live
// for the call.
impl Gl for WebGl {
    fn version(&self) -> Version {
        Version {
            major: 3,
            minor: 0,
            is_embedded: true,
        }
    }
    unsafe fn active_texture(&self, unit: u32) {
        active_texture(unit)
    }
    unsafe fn attach_shader(&self, program: Program, shader: Shader) {
        attach_shader(program.0.get(), shader.0.get())
    }
    unsafe fn bind_attrib_location(&self, program: Program, index: u32, name: &str) {
        bind_attrib_location(program.0.get(), index, name.as_ptr(), name.len() as u32)
    }
    unsafe fn bind_buffer(&self, target: u32, buffer: Option<Buffer>) {
        bind_buffer(target, raw(buffer, |h| h.0))
    }
    unsafe fn bind_framebuffer(&self, target: u32, framebuffer: Option<Framebuffer>) {
        bind_framebuffer(target, raw(framebuffer, |h| h.0))
    }
    unsafe fn bind_renderbuffer(&self, target: u32, renderbuffer: Option<Renderbuffer>) {
        bind_renderbuffer(target, raw(renderbuffer, |h| h.0))
    }
    unsafe fn bind_texture(&self, target: u32, texture: Option<Texture>) {
        bind_texture(target, raw(texture, |h| h.0))
    }
    unsafe fn bind_vertex_array(&self, vertex_array: Option<VertexArray>) {
        bind_vertex_array(raw(vertex_array, |h| h.0))
    }
    unsafe fn blend_func(&self, src: u32, dst: u32) {
        blend_func(src, dst)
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
        blit_framebuffer(
            src_x0, src_y0, src_x1, src_y1, dst_x0, dst_y0, dst_x1, dst_y1, mask, filter,
        )
    }
    unsafe fn buffer_data_u8_slice(&self, target: u32, data: &[u8], usage: u32) {
        buffer_data(target, data.as_ptr(), data.len() as u32, usage)
    }
    unsafe fn check_framebuffer_status(&self, target: u32) -> u32 {
        check_framebuffer_status(target)
    }
    unsafe fn clear(&self, mask: u32) {
        clear(mask)
    }
    unsafe fn clear_color(&self, red: f32, green: f32, blue: f32, alpha: f32) {
        clear_color(red, green, blue, alpha)
    }
    unsafe fn clear_depth_f32(&self, depth: f32) {
        clear_depth(depth)
    }
    unsafe fn compile_shader(&self, shader: Shader) {
        compile_shader(shader.0.get())
    }
    unsafe fn create_buffer(&self) -> Result<Buffer, String> {
        made(create_buffer(), "buffer", Buffer)
    }
    unsafe fn create_framebuffer(&self) -> Result<Framebuffer, String> {
        made(create_framebuffer(), "framebuffer", Framebuffer)
    }
    unsafe fn create_program(&self) -> Result<Program, String> {
        made(create_program(), "program", Program)
    }
    unsafe fn create_renderbuffer(&self) -> Result<Renderbuffer, String> {
        made(create_renderbuffer(), "renderbuffer", Renderbuffer)
    }
    unsafe fn create_shader(&self, shader_type: u32) -> Result<Shader, String> {
        made(create_shader(shader_type), "shader", Shader)
    }
    unsafe fn create_texture(&self) -> Result<Texture, String> {
        made(create_texture(), "texture", Texture)
    }
    unsafe fn create_vertex_array(&self) -> Result<VertexArray, String> {
        made(create_vertex_array(), "vertex array", VertexArray)
    }
    unsafe fn delete_buffer(&self, buffer: Buffer) {
        delete_buffer(buffer.0.get())
    }
    unsafe fn delete_framebuffer(&self, framebuffer: Framebuffer) {
        delete_framebuffer(framebuffer.0.get())
    }
    unsafe fn delete_renderbuffer(&self, renderbuffer: Renderbuffer) {
        delete_renderbuffer(renderbuffer.0.get())
    }
    unsafe fn delete_shader(&self, shader: Shader) {
        delete_shader(shader.0.get())
    }
    unsafe fn delete_texture(&self, texture: Texture) {
        delete_texture(texture.0.get())
    }
    unsafe fn delete_vertex_array(&self, vertex_array: VertexArray) {
        delete_vertex_array(vertex_array.0.get())
    }
    unsafe fn depth_func(&self, func: u32) {
        depth_func(func)
    }
    unsafe fn depth_mask(&self, value: bool) {
        depth_mask(u32::from(value))
    }
    unsafe fn detach_shader(&self, program: Program, shader: Shader) {
        detach_shader(program.0.get(), shader.0.get())
    }
    unsafe fn disable(&self, parameter: u32) {
        disable(parameter)
    }
    unsafe fn disable_vertex_attrib_array(&self, index: u32) {
        disable_vertex_attrib_array(index)
    }
    unsafe fn draw_arrays(&self, mode: u32, first: i32, count: i32) {
        draw_arrays(mode, first, count)
    }
    unsafe fn draw_arrays_instanced(&self, mode: u32, first: i32, count: i32, instance_count: i32) {
        draw_arrays_instanced(mode, first, count, instance_count)
    }
    unsafe fn draw_buffers(&self, buffers: &[u32]) {
        draw_buffers(buffers.as_ptr(), buffers.len() as u32)
    }
    unsafe fn draw_elements(&self, mode: u32, count: i32, element_type: u32, offset: i32) {
        draw_elements(mode, count, element_type, offset)
    }
    unsafe fn draw_elements_instanced(
        &self,
        mode: u32,
        count: i32,
        element_type: u32,
        offset: i32,
        instance_count: i32,
    ) {
        draw_elements_instanced(mode, count, element_type, offset, instance_count)
    }
    unsafe fn enable(&self, parameter: u32) {
        enable(parameter)
    }
    unsafe fn enable_vertex_attrib_array(&self, index: u32) {
        enable_vertex_attrib_array(index)
    }
    unsafe fn framebuffer_renderbuffer(
        &self,
        target: u32,
        attachment: u32,
        renderbuffer_target: u32,
        renderbuffer: Option<Renderbuffer>,
    ) {
        framebuffer_renderbuffer(
            target,
            attachment,
            renderbuffer_target,
            raw(renderbuffer, |h| h.0),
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
        framebuffer_texture_2d(
            target,
            attachment,
            texture_target,
            raw(texture, |h| h.0),
            level,
        )
    }
    /// The browser draws in another process, and `getError` waits for it to
    /// have done all it was asked: a quarter of a frame, each frame. An
    /// error stays until it is asked for, so it is asked for at first, when
    /// a browser that cannot draw a page shows it, and then seldom. A lost
    /// context throws nothing and draws nothing: whether it is lost is told
    /// at once, without the other process, and is asked each time.
    unsafe fn get_error(&self) -> u32 {
        if is_context_lost() != 0 {
            return CONTEXT_LOST_WEBGL;
        }
        static ASKED: AtomicU32 = AtomicU32::new(0);
        let n = ASKED.fetch_add(1, Ordering::Relaxed);
        let every = ERRORS_EVERY[usize::from(n >= ERRORS_SOON)];
        if n < ERRORS_FIRST || n % every == 0 {
            get_error()
        } else {
            vy_render::gles::NO_ERROR
        }
    }
    unsafe fn get_parameter_i32(&self, parameter: u32) -> i32 {
        get_parameter_i32(parameter)
    }
    unsafe fn get_parameter_string(&self, parameter: u32) -> String {
        text(|dst, cap| get_parameter_string(parameter, dst, cap))
    }
    unsafe fn get_program_info_log(&self, program: Program) -> String {
        text(|dst, cap| get_program_info_log(program.0.get(), dst, cap))
    }
    unsafe fn get_program_link_status(&self, program: Program) -> bool {
        get_program_link_status(program.0.get()) != 0
    }
    unsafe fn get_shader_compile_status(&self, shader: Shader) -> bool {
        get_shader_compile_status(shader.0.get()) != 0
    }
    unsafe fn get_shader_info_log(&self, shader: Shader) -> String {
        text(|dst, cap| get_shader_info_log(shader.0.get(), dst, cap))
    }
    unsafe fn get_uniform_location(&self, program: Program, name: &str) -> Option<UniformLocation> {
        // Asked for by name in every frame, and the same each time: the glue
        // is asked once, and its text read once.
        let of = program.0.get();
        let at = PLACES.with_borrow_mut(|all| {
            let its = all.entry(of).or_default();
            if let Some(n) = its.get(name) {
                return *n;
            }
            let n = get_uniform_location(of, name.as_ptr(), name.len() as u32);
            its.insert(name.into(), n);
            n
        });
        (at != 0).then_some(UniformLocation(at))
    }
    unsafe fn link_program(&self, program: Program) {
        link_program(program.0.get())
    }
    unsafe fn pixel_store_i32(&self, parameter: u32, value: i32) {
        pixel_store_i32(parameter, value)
    }
    unsafe fn read_buffer(&self, src: u32) {
        read_buffer(src)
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
        let PixelPackData::Slice(into) = pixels;
        let (ptr, len) = into.map_or((std::ptr::null_mut(), 0), |s| (s.as_mut_ptr(), s.len()));
        read_pixels(x, y, width, height, format, gltype, ptr, len as u32)
    }
    unsafe fn renderbuffer_storage(
        &self,
        target: u32,
        internal_format: u32,
        width: i32,
        height: i32,
    ) {
        renderbuffer_storage(target, internal_format, width, height)
    }
    unsafe fn renderbuffer_storage_multisample(
        &self,
        target: u32,
        samples: i32,
        internal_format: u32,
        width: i32,
        height: i32,
    ) {
        renderbuffer_storage_multisample(target, samples, internal_format, width, height)
    }
    unsafe fn scissor(&self, x: i32, y: i32, width: i32, height: i32) {
        scissor(x, y, width, height)
    }
    unsafe fn shader_source(&self, shader: Shader, source: &str) {
        shader_source(shader.0.get(), source.as_ptr(), source.len() as u32)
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
        let (ptr, len) = bytes(&pixels);
        tex_image_2d(
            target,
            level,
            internal_format,
            width,
            height,
            border,
            format,
            ty,
            ptr,
            len,
        )
    }
    unsafe fn tex_parameter_i32(&self, target: u32, parameter: u32, value: i32) {
        tex_parameter_i32(target, parameter, value)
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
        let (ptr, len) = bytes(&pixels);
        tex_sub_image_2d(
            target, level, x_offset, y_offset, width, height, format, ty, ptr, len,
        )
    }
    unsafe fn uniform_1_f32(&self, l: Option<&UniformLocation>, x: f32) {
        uniform_1_f32(location(l), x)
    }
    unsafe fn uniform_1_f32_slice(&self, l: Option<&UniformLocation>, v: &[f32]) {
        uniform_1_f32_slice(location(l), v.as_ptr(), v.len() as u32)
    }
    unsafe fn uniform_1_i32(&self, l: Option<&UniformLocation>, x: i32) {
        uniform_1_i32(location(l), x)
    }
    unsafe fn uniform_2_f32(&self, l: Option<&UniformLocation>, x: f32, y: f32) {
        uniform_2_f32(location(l), x, y)
    }
    unsafe fn uniform_2_i32(&self, l: Option<&UniformLocation>, x: i32, y: i32) {
        uniform_2_i32(location(l), x, y)
    }
    unsafe fn uniform_3_f32(&self, l: Option<&UniformLocation>, x: f32, y: f32, z: f32) {
        uniform_3_f32(location(l), x, y, z)
    }
    unsafe fn uniform_3_f32_slice(&self, l: Option<&UniformLocation>, v: &[f32]) {
        uniform_3_f32_slice(location(l), v.as_ptr(), v.len() as u32)
    }
    unsafe fn uniform_4_f32(&self, l: Option<&UniformLocation>, x: f32, y: f32, z: f32, w: f32) {
        uniform_4_f32(location(l), x, y, z, w)
    }
    unsafe fn uniform_matrix_3_f32_slice(
        &self,
        l: Option<&UniformLocation>,
        transpose: bool,
        v: &[f32],
    ) {
        uniform_matrix_3_f32_slice(
            location(l),
            u32::from(transpose),
            v.as_ptr(),
            v.len() as u32,
        )
    }
    unsafe fn uniform_matrix_4_f32_slice(
        &self,
        l: Option<&UniformLocation>,
        transpose: bool,
        v: &[f32],
    ) {
        uniform_matrix_4_f32_slice(
            location(l),
            u32::from(transpose),
            v.as_ptr(),
            v.len() as u32,
        )
    }
    unsafe fn use_program(&self, program: Option<Program>) {
        use_program(raw(program, |h| h.0))
    }
    unsafe fn vertex_attrib_divisor(&self, index: u32, divisor: u32) {
        vertex_attrib_divisor(index, divisor)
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
        vertex_attrib_pointer_f32(
            index,
            size,
            data_type,
            u32::from(normalized),
            stride,
            offset,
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
        vertex_attrib_pointer_i32(index, size, data_type, stride, offset)
    }
    unsafe fn viewport(&self, x: i32, y: i32, width: i32, height: i32) {
        viewport(x, y, width, height)
    }
}
