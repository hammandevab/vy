//! The imports of namespace `vy`, untyped: the 32 of ABI 1.0
//! (SPEC-5.2.1..5.2.13), `dl_sprite` and the 3D layer's four of 1.1
//! (SPEC-D.2.1, SPEC-D.5.1–D.5.4), `pointer_lock` of 1.2 (SPEC-E.2.1),
//! sound's three of 1.3 (SPEC-F.2.1), `id_sign` of 1.4 (SPEC-G.2.2) and
//! Brev's three of 1.7 (SPEC-J.2.2 to SPEC-J.2.4) and sealed text's ten
//! of 1.8 (SPEC-K.2.3 to SPEC-K.2.12).
//! A module imports only what it calls, so a page that draws no sprite
//! and no 3D layer, locks no mouse, makes no sound and asks for no
//! identity is still a 1.0 module (SPEC-4.3.4).
//!
//! On `wasm32-unknown-unknown` these are the real imports; natively they
//! dispatch to [`crate::mock::MockHost`] on the current thread. The signatures
//! are exactly `vy_abi::imports()`; `tests::spec_5_2_all_imports_bound` keeps the
//! native copy honest. Every function is `unsafe` on both targets because the
//! pointer arguments must be valid for `len` bytes.

#[cfg(target_arch = "wasm32")]
mod ffi {
    #[link(wasm_import_module = "vy")]
    extern "C" {
        pub fn abi_version() -> i32;
        pub fn log(level: i32, ptr: *const u8, len: i32) -> i32;
        pub fn request_frame();
        pub fn exit(code: i32);
        pub fn dl_begin() -> i32;
        pub fn dl_end() -> i32;
        pub fn dl_rect(x: f32, y: f32, w: f32, h: f32, radius: f32, color: i32) -> i32;
        pub fn dl_text(x: f32, y: f32, w: f32, style_id: i32, ptr: *const u8, len: i32) -> i64;
        pub fn dl_image(x: f32, y: f32, w: f32, h: f32, resource_id: i32, fit: i32) -> i32;
        pub fn dl_sprite(
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            resource_id: i32,
            sx: i32,
            sy: i32,
            sw: i32,
            sh: i32,
            flags: i32,
        ) -> i32;
        pub fn dl_picture(
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            resource_id: i32,
            sx: i32,
            sy: i32,
            sw: i32,
            sh: i32,
            tint: i32,
        ) -> i32;
        pub fn dl_path(ptr: *const u8, len: i32, color: i32, stroke_w: f32) -> i32;
        pub fn dl_clip_push(x: f32, y: f32, w: f32, h: f32, radius: f32) -> i32;
        pub fn dl_clip_pop() -> i32;
        pub fn m3_model(ptr: *const u8, len: i32) -> i32;
        pub fn m3_drop(model: i32) -> i32;
        pub fn dl_scene(ptr: *const u8) -> i32;
        pub fn dl_mesh(model: i32, ptr: *const u8) -> i32;
        pub fn dl_look(ptr: *const u8) -> i32;
        pub fn dl_light(ptr: *const u8) -> i32;
        pub fn dl_glass(model: i32, ptr: *const u8) -> i32;
        pub fn dl_shade(ptr: *const u8) -> i32;
        pub fn dl_grade(ptr: *const u8) -> i32;
        pub fn dl_toon(ptr: *const u8) -> i32;
        pub fn dl_focus(ptr: *const u8) -> i32;
        pub fn dl_rim(ptr: *const u8) -> i32;
        pub fn dl_air(ptr: *const u8) -> i32;
        pub fn dl_water(model: i32, ptr: *const u8) -> i32;
        pub fn dl_many(model: i32, ptr: *const u8, count: i32) -> i32;
        pub fn dl_matter(ptr: *const u8) -> i32;
        pub fn dl_cut(image: i32, edge: f32) -> i32;
        pub fn dl_mirror(height: f32, ripple: f32) -> i32;
        pub fn dl_far(x: f32, y: f32, z: f32, radius: f32, reach: f32) -> i32;
        pub fn dl_sheer(image: i32, amount: f32) -> i32;
        pub fn dl_wind(image: i32, x: f32, z: f32, phase: f32) -> i32;
        pub fn dl_clouds(image: i32, scale: f32, x: f32, z: f32, strength: f32) -> i32;
        pub fn res_read(id: i32, at: i32, dst_ptr: *mut u8, max: i32) -> i32;
        pub fn dl_relief(ptr: *const u8) -> i32;
        pub fn m3_skin(ptr: *const u8, len: i32) -> i32;
        pub fn dl_bend(model: i32, ptr: *const u8, joints: i32) -> i32;
        pub fn dl_sparks(ptr: *const u8, count: i32) -> i32;
        pub fn dl_trail(ptr: *const u8, count: i32) -> i32;
        pub fn text_style(font_resource_id: i32, size_px: f32, weight: i32, color: i32) -> i32;
        pub fn text_measure(style_id: i32, max_w: f32, ptr: *const u8, len: i32) -> i64;
        pub fn text_caret(style_id: i32, ptr: *const u8, len: i32, byte_offset: i32) -> i64;
        pub fn key_down(code: i32) -> i32;
        pub fn ime_begin(x: f32, y: f32, w: f32, h: f32) -> i32;
        pub fn ime_end() -> i32;
        pub fn pointer_lock(on: i32) -> i32;
        pub fn snd_sample(ptr: *const u8, len: i32, rate: i32) -> i32;
        pub fn snd_drop(sound: i32) -> i32;
        pub fn snd_play(sound: i32, left: i32, right: i32, pitch: i32) -> i32;
        pub fn snd_open(id: i32) -> i32;
        pub fn snd_scene(ptr: *const u8, count: i32) -> i32;
        pub fn res_ready(id: i32) -> i32;
        pub fn id_sign(ptr: *const u8, len: i32) -> i32;
        pub fn msg_device(ptr: *const u8, len: i32) -> i32;
        pub fn msg_seal(ptr: *const u8, len: i32) -> i32;
        pub fn msg_open(ptr: *const u8, len: i32) -> i32;
        pub fn msg_hold(ptr: *const u8, len: i32) -> i32;
        pub fn msg_measure(letter: i32, w: f32, look: i32) -> i32;
        pub fn dl_letter(
            letter: i32,
            x: f32,
            y: f32,
            w: f32,
            look: i32,
            color: i32,
            flags: i32,
        ) -> i32;
        pub fn sem_letter(node_id: i32, letter: i32) -> i32;
        pub fn msg_talk(ptr: *const u8, len: i32) -> i32;
        pub fn dl_compose(
            talk: i32,
            node_id: i32,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            look: i32,
            color: i32,
            max: i32,
        ) -> i32;
        pub fn dl_find(node_id: i32, x: f32, y: f32, w: f32, h: f32, look: i32, color: i32) -> i32;
        pub fn msg_forward(letter: i32, talk: i32) -> i32;
        pub fn msg_copy(letter: i32) -> i32;
        pub fn msg_drop(handle: i32) -> i32;
        pub fn fetch_begin(
            method: i32,
            url_ptr: *const u8,
            url_len: i32,
            body_ptr: *const u8,
            body_len: i32,
        ) -> i32;
        pub fn fetch_poll(req_id: i32) -> i32;
        pub fn fetch_read(req_id: i32, dst_ptr: *mut u8, max: i32) -> i32;
        pub fn fetch_cancel(req_id: i32) -> i32;
        pub fn state_put(key_ptr: *const u8, key_len: i32, val_ptr: *const u8, val_len: i32)
            -> i32;
        pub fn state_get(key_ptr: *const u8, key_len: i32, dst_ptr: *mut u8, max: i32) -> i32;
        pub fn state_delete(key_ptr: *const u8, key_len: i32) -> i32;
        pub fn navigate(url_ptr: *const u8, url_len: i32, replace: i32) -> i32;
        pub fn link_register(
            id: i32,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            url_ptr: *const u8,
            url_len: i32,
        ) -> i32;
        pub fn now_ms() -> i64;
        pub fn random(dst_ptr: *mut u8, len: i32) -> i32;
        pub fn clipboard_read(dst_ptr: *mut u8, max: i32) -> i32;
        pub fn clipboard_write(ptr: *const u8, len: i32) -> i32;
        pub fn sem_node(
            id: i32,
            parent_id: i32,
            role: i32,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            ptr: *const u8,
            len: i32,
        ) -> i32;
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod ffi {
    //! Native stand-ins: each forwards to the thread's `MockHost`, reading
    //! `(ptr, len)` as a slice exactly as the host would read module memory.
    #![allow(clippy::missing_safety_doc)]

    use crate::mock::with;
    use core::slice;

    unsafe fn bytes<'a>(ptr: *const u8, len: i32) -> &'a [u8] {
        if ptr.is_null() || len <= 0 {
            &[]
        } else {
            slice::from_raw_parts(ptr, len as usize)
        }
    }

    unsafe fn bytes_mut<'a>(ptr: *mut u8, len: i32) -> &'a mut [u8] {
        if ptr.is_null() || len <= 0 {
            &mut []
        } else {
            slice::from_raw_parts_mut(ptr, len as usize)
        }
    }

    pub unsafe fn abi_version() -> i32 {
        with(|h| h.abi_version())
    }
    pub unsafe fn log(level: i32, ptr: *const u8, len: i32) -> i32 {
        let b = bytes(ptr, len);
        with(|h| h.log(level, b))
    }
    pub unsafe fn request_frame() {
        with(|h| h.request_frame())
    }
    pub unsafe fn exit(code: i32) {
        with(|h| h.exit(code))
    }
    pub unsafe fn dl_begin() -> i32 {
        with(|h| h.dl_begin())
    }
    pub unsafe fn dl_end() -> i32 {
        with(|h| h.dl_end())
    }
    pub unsafe fn dl_rect(x: f32, y: f32, w: f32, h: f32, radius: f32, color: i32) -> i32 {
        with(|m| m.dl_rect(x, y, w, h, radius, color))
    }
    pub unsafe fn dl_text(x: f32, y: f32, w: f32, style_id: i32, ptr: *const u8, len: i32) -> i64 {
        let b = bytes(ptr, len);
        with(|m| m.dl_text(x, y, w, style_id, b))
    }
    pub unsafe fn dl_image(x: f32, y: f32, w: f32, h: f32, resource_id: i32, fit: i32) -> i32 {
        with(|m| m.dl_image(x, y, w, h, resource_id, fit))
    }
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn dl_sprite(
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: i32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        flags: i32,
    ) -> i32 {
        with(|m| m.dl_sprite(x, y, w, h, resource_id, [sx, sy, sw, sh], flags))
    }
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn dl_picture(
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: i32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        tint: i32,
    ) -> i32 {
        with(|m| m.dl_picture(x, y, w, h, resource_id, [sx, sy, sw, sh], tint))
    }
    pub unsafe fn dl_path(ptr: *const u8, len: i32, color: i32, stroke_w: f32) -> i32 {
        let b = bytes(ptr, len);
        with(|m| m.dl_path(b, color, stroke_w))
    }
    pub unsafe fn dl_clip_push(x: f32, y: f32, w: f32, h: f32, radius: f32) -> i32 {
        with(|m| m.dl_clip_push(x, y, w, h, radius))
    }
    pub unsafe fn dl_clip_pop() -> i32 {
        with(|m| m.dl_clip_pop())
    }
    pub unsafe fn m3_model(ptr: *const u8, len: i32) -> i32 {
        let b = bytes(ptr, len);
        with(|m| m.m3_model(b, len))
    }
    pub unsafe fn m3_drop(model: i32) -> i32 {
        with(|m| m.m3_drop(model))
    }
    pub unsafe fn dl_scene(ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::SCENE_ARG_BYTES as i32);
        with(|m| m.dl_scene(b))
    }
    pub unsafe fn dl_mesh(model: i32, ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::MESH_ARG_BYTES as i32);
        with(|m| m.dl_mesh(model, b))
    }
    pub unsafe fn dl_look(ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::LOOK_ARG_BYTES as i32);
        with(|m| m.dl_look(b))
    }
    pub unsafe fn dl_light(ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::LIGHT_ARG_BYTES as i32);
        with(|m| m.dl_light(b))
    }
    pub unsafe fn dl_glass(model: i32, ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::GLASS_ARG_BYTES as i32);
        with(|m| m.dl_glass(model, b))
    }
    pub unsafe fn dl_shade(ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::SHADE_ARG_BYTES as i32);
        with(|m| m.dl_shade(b))
    }
    pub unsafe fn dl_grade(ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::GRADE_ARG_BYTES as i32);
        with(|m| m.dl_grade(b))
    }
    pub unsafe fn dl_toon(ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::TOON_ARG_BYTES as i32);
        with(|m| m.dl_toon(b))
    }
    pub unsafe fn dl_focus(ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::FOCUS_ARG_BYTES as i32);
        with(|m| m.dl_focus(b))
    }
    pub unsafe fn dl_rim(ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::RIM_ARG_BYTES as i32);
        with(|m| m.dl_rim(b))
    }
    pub unsafe fn dl_air(ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::AIR_ARG_BYTES as i32);
        with(|m| m.dl_air(b))
    }
    pub unsafe fn dl_water(model: i32, ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::WATER_ARG_BYTES as i32);
        with(|m| m.dl_water(model, b))
    }
    pub unsafe fn dl_matter(ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::MATTER_ARG_BYTES as i32);
        with(|m| m.dl_matter(b))
    }
    pub unsafe fn dl_cut(image: i32, edge: f32) -> i32 {
        with(|m| m.dl_cut(image, edge))
    }
    pub unsafe fn dl_mirror(height: f32, ripple: f32) -> i32 {
        with(|m| m.dl_mirror(height, ripple))
    }
    pub unsafe fn dl_far(x: f32, y: f32, z: f32, radius: f32, reach: f32) -> i32 {
        with(|m| m.dl_far([x, y, z], radius, reach))
    }
    pub unsafe fn dl_sheer(image: i32, amount: f32) -> i32 {
        with(|m| m.dl_sheer(image, amount))
    }
    pub unsafe fn dl_wind(image: i32, x: f32, z: f32, phase: f32) -> i32 {
        with(|m| m.dl_wind(image, x, z, phase))
    }
    pub unsafe fn res_read(id: i32, at: i32, dst_ptr: *mut u8, max: i32) -> i32 {
        let got = with(|h| h.res_read(id, at, max));
        match got {
            Ok(bytes) => {
                if max == 0 {
                    return bytes.len() as i32;
                }
                core::ptr::copy_nonoverlapping(bytes.as_ptr(), dst_ptr, bytes.len());
                bytes.len() as i32
            }
            Err(code) => code,
        }
    }
    pub unsafe fn dl_clouds(image: i32, scale: f32, x: f32, z: f32, strength: f32) -> i32 {
        with(|m| m.dl_clouds(image, [scale, x, z, strength]))
    }
    pub unsafe fn dl_many(model: i32, ptr: *const u8, count: i32) -> i32 {
        let len = vy_abi::m3::many_arg_bytes(u32::try_from(count).unwrap_or(0));
        let b = bytes(ptr, len as i32);
        with(|m| m.dl_many(model, b, count))
    }
    pub unsafe fn dl_relief(ptr: *const u8) -> i32 {
        let b = bytes(ptr, vy_abi::m3::RELIEF_ARG_BYTES as i32);
        with(|m| m.dl_relief(b))
    }
    pub unsafe fn m3_skin(ptr: *const u8, len: i32) -> i32 {
        let b = bytes(ptr, len);
        with(|m| m.m3_skin(b, len))
    }
    pub unsafe fn dl_bend(model: i32, ptr: *const u8, joints: i32) -> i32 {
        let len = vy_abi::m3::bend_arg_bytes(joints.clamp(0, 256) as u32) as i32;
        let b = bytes(ptr, len);
        with(|m| m.dl_bend(model, b, joints))
    }
    pub unsafe fn dl_sparks(ptr: *const u8, count: i32) -> i32 {
        let n = count.clamp(0, vy_abi::m3::MAX_SPARKS as i32) as u32;
        let b = bytes(ptr, vy_abi::m3::sparks_arg_bytes(n) as i32);
        with(|m| m.dl_sparks(b, count))
    }
    pub unsafe fn dl_trail(ptr: *const u8, count: i32) -> i32 {
        let n = count.clamp(0, vy_abi::m3::TRAIL_POINTS.1 as i32) as u32;
        let b = bytes(ptr, vy_abi::m3::trail_arg_bytes(n) as i32);
        with(|m| m.dl_trail(b, count))
    }
    pub unsafe fn text_style(font_resource_id: i32, size_px: f32, weight: i32, color: i32) -> i32 {
        with(|m| m.text_style(font_resource_id, size_px, weight, color))
    }
    pub unsafe fn text_measure(style_id: i32, max_w: f32, ptr: *const u8, len: i32) -> i64 {
        let b = bytes(ptr, len);
        with(|m| m.text_measure(style_id, max_w, b))
    }
    pub unsafe fn text_caret(style_id: i32, ptr: *const u8, len: i32, byte_offset: i32) -> i64 {
        let b = bytes(ptr, len);
        with(|m| m.text_caret(style_id, b, byte_offset))
    }
    pub unsafe fn key_down(code: i32) -> i32 {
        with(|m| m.key_down(code))
    }
    pub unsafe fn ime_begin(x: f32, y: f32, w: f32, h: f32) -> i32 {
        with(|m| m.ime_begin(x, y, w, h))
    }
    pub unsafe fn ime_end() -> i32 {
        with(|m| m.ime_end())
    }
    pub unsafe fn pointer_lock(on: i32) -> i32 {
        with(|m| m.pointer_lock(on))
    }
    pub unsafe fn snd_sample(ptr: *const u8, len: i32, rate: i32) -> i32 {
        let b = bytes(ptr, len);
        with(|m| m.snd_sample(b, len, rate))
    }
    pub unsafe fn snd_drop(sound: i32) -> i32 {
        with(|m| m.snd_drop(sound))
    }
    pub unsafe fn snd_play(sound: i32, left: i32, right: i32, pitch: i32) -> i32 {
        with(|m| m.snd_play(sound, left, right, pitch))
    }
    pub unsafe fn res_ready(id: i32) -> i32 {
        with(|m| m.res_ready(id))
    }
    pub unsafe fn snd_open(id: i32) -> i32 {
        with(|m| m.snd_open(id))
    }
    pub unsafe fn snd_scene(ptr: *const u8, count: i32) -> i32 {
        let len = vy_abi::scene::HEAD_BYTES as i32
            + count.clamp(0, vy_abi::scene::MAX_VOICES) * vy_abi::scene::VOICE_BYTES as i32;
        let b = bytes(ptr, len);
        with(|m| m.snd_scene(b, count))
    }
    pub unsafe fn id_sign(ptr: *const u8, len: i32) -> i32 {
        let b = bytes(ptr, len);
        with(|m| m.id_sign(b, len))
    }
    pub unsafe fn msg_device(ptr: *const u8, len: i32) -> i32 {
        let b = bytes(ptr, len);
        with(|m| m.msg_request("msg_device", b, len))
    }
    pub unsafe fn msg_seal(ptr: *const u8, len: i32) -> i32 {
        let b = bytes(ptr, len);
        with(|m| m.msg_request("msg_seal", b, len))
    }
    pub unsafe fn msg_open(ptr: *const u8, len: i32) -> i32 {
        let b = bytes(ptr, len);
        with(|m| m.msg_request("msg_open", b, len))
    }
    pub unsafe fn msg_hold(ptr: *const u8, len: i32) -> i32 {
        let b = bytes(ptr, len);
        with(|m| m.sealed("msg_hold", &[f64::from(len)], b))
    }
    pub unsafe fn msg_measure(letter: i32, w: f32, look: i32) -> i32 {
        let n = [f64::from(letter), f64::from(w), f64::from(look)];
        with(|m| m.sealed("msg_measure", &n, &[]))
    }
    pub unsafe fn dl_letter(
        letter: i32,
        x: f32,
        y: f32,
        w: f32,
        look: i32,
        color: i32,
        flags: i32,
    ) -> i32 {
        let n = [letter, look, color, flags].map(f64::from);
        let at = [x, y, w].map(f64::from);
        with(|m| {
            m.sealed(
                "dl_letter",
                &[n[0], at[0], at[1], at[2], n[1], n[2], n[3]],
                &[],
            )
        })
    }
    pub unsafe fn sem_letter(node_id: i32, letter: i32) -> i32 {
        with(|m| m.sealed("sem_letter", &[f64::from(node_id), f64::from(letter)], &[]))
    }
    pub unsafe fn msg_talk(ptr: *const u8, len: i32) -> i32 {
        let b = bytes(ptr, len);
        with(|m| m.sealed("msg_talk", &[f64::from(len)], b))
    }
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn dl_compose(
        talk: i32,
        node_id: i32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        look: i32,
        color: i32,
        max: i32,
    ) -> i32 {
        let n = [
            f64::from(talk),
            f64::from(node_id),
            f64::from(x),
            f64::from(y),
            f64::from(w),
            f64::from(h),
            f64::from(look),
            f64::from(color),
            f64::from(max),
        ];
        with(|m| m.sealed("dl_compose", &n, &[]))
    }
    pub unsafe fn dl_find(
        node_id: i32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        look: i32,
        color: i32,
    ) -> i32 {
        let n = [
            f64::from(node_id),
            f64::from(x),
            f64::from(y),
            f64::from(w),
            f64::from(h),
            f64::from(look),
            f64::from(color),
        ];
        with(|m| m.sealed("dl_find", &n, &[]))
    }
    pub unsafe fn msg_forward(letter: i32, talk: i32) -> i32 {
        with(|m| m.sealed("msg_forward", &[f64::from(letter), f64::from(talk)], &[]))
    }
    pub unsafe fn msg_copy(letter: i32) -> i32 {
        with(|m| m.sealed("msg_copy", &[f64::from(letter)], &[]))
    }
    pub unsafe fn msg_drop(handle: i32) -> i32 {
        with(|m| m.sealed("msg_drop", &[f64::from(handle)], &[]))
    }
    pub unsafe fn fetch_begin(
        method: i32,
        url_ptr: *const u8,
        url_len: i32,
        body_ptr: *const u8,
        body_len: i32,
    ) -> i32 {
        let (u, b) = (bytes(url_ptr, url_len), bytes(body_ptr, body_len));
        with(|m| m.fetch_begin(method, u, b))
    }
    pub unsafe fn fetch_poll(req_id: i32) -> i32 {
        with(|m| m.fetch_poll(req_id))
    }
    pub unsafe fn fetch_read(req_id: i32, dst_ptr: *mut u8, max: i32) -> i32 {
        let d = bytes_mut(dst_ptr, max);
        with(|m| m.fetch_read(req_id, d))
    }
    pub unsafe fn fetch_cancel(req_id: i32) -> i32 {
        with(|m| m.fetch_cancel(req_id))
    }
    pub unsafe fn state_put(
        key_ptr: *const u8,
        key_len: i32,
        val_ptr: *const u8,
        val_len: i32,
    ) -> i32 {
        let (k, v) = (bytes(key_ptr, key_len), bytes(val_ptr, val_len));
        with(|m| m.state_put(k, v))
    }
    pub unsafe fn state_get(key_ptr: *const u8, key_len: i32, dst_ptr: *mut u8, max: i32) -> i32 {
        let k = bytes(key_ptr, key_len);
        let d = bytes_mut(dst_ptr, max);
        with(|m| m.state_get(k, d))
    }
    pub unsafe fn state_delete(key_ptr: *const u8, key_len: i32) -> i32 {
        let k = bytes(key_ptr, key_len);
        with(|m| m.state_delete(k))
    }
    pub unsafe fn navigate(url_ptr: *const u8, url_len: i32, replace: i32) -> i32 {
        let u = bytes(url_ptr, url_len);
        with(|m| m.navigate(u, replace))
    }
    pub unsafe fn link_register(
        id: i32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        url_ptr: *const u8,
        url_len: i32,
    ) -> i32 {
        let u = bytes(url_ptr, url_len);
        with(|m| m.link_register(id, x, y, w, h, u))
    }
    pub unsafe fn now_ms() -> i64 {
        with(|m| m.now_ms())
    }
    pub unsafe fn random(dst_ptr: *mut u8, len: i32) -> i32 {
        let d = bytes_mut(dst_ptr, len);
        with(|m| m.random(d))
    }
    pub unsafe fn clipboard_read(dst_ptr: *mut u8, max: i32) -> i32 {
        let d = bytes_mut(dst_ptr, max);
        with(|m| m.clipboard_read(d))
    }
    pub unsafe fn clipboard_write(ptr: *const u8, len: i32) -> i32 {
        let b = bytes(ptr, len);
        with(|m| m.clipboard_write(b))
    }
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn sem_node(
        id: i32,
        parent_id: i32,
        role: i32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        ptr: *const u8,
        len: i32,
    ) -> i32 {
        let b = bytes(ptr, len);
        with(|m| m.sem_node(id, parent_id, role, x, y, w, h, b))
    }
}

pub(crate) use ffi::*;

/// `(ptr, len)` of a byte string as the imports take it. The ABI carries
/// lengths as `i32`; every typed binding caps the length against
/// `vy_abi::limits` before calling, so the cast cannot truncate.
pub(crate) fn pl(bytes: &[u8]) -> (*const u8, i32) {
    (bytes.as_ptr(), bytes.len() as i32)
}
