//! The client's rules linked for the web page: the imports are the
//! engine-free functions in `crates/vy-runtime/src/host.rs` and
//! `sealed.rs`, built here unchanged; this file is the registration that
//! `vy-runtime`'s `wasm.rs` makes for wasmtime, made for the shim in
//! `wasmtime/` (W1, docs/webb/W0.md punkt 2). The page's memory is read
//! and written through `page::PageMemory`, one range at a time and only
//! when a rule asks for it (granskning 0120, fynd 1).

use crate::host::{self, Host, MsgKind};
use crate::page::PageMemory;
use crate::sealed;
use std::borrow::Cow;
use wasmtime::{Caller, Linker, Trap};

/// The page's memory, `size` bytes, in the other program: every read is a
/// copy of exactly the range a rule asks for, every write a copy back.
pub(crate) struct JsMemory {
    pub(crate) size: u32,
}

impl JsMemory {
    fn inside(&self, ptr: u32, len: u32) -> bool {
        ptr.checked_add(len).is_some_and(|end| end <= self.size)
    }
}

impl PageMemory for JsMemory {
    fn read(&self, ptr: u32, len: u32) -> Option<Cow<'_, [u8]>> {
        if !self.inside(ptr, len) {
            return None;
        }
        let mut bytes = vec![0; len as usize];
        // SAFETY: `bytes` holds `len` bytes.
        unsafe { crate::page_in(ptr, len, bytes.as_mut_ptr()) };
        Some(Cow::Owned(bytes))
    }

    fn write(&mut self, ptr: u32, len: u32, fill: &mut dyn FnMut(&mut [u8])) -> bool {
        if !self.inside(ptr, len) {
            return false;
        }
        let mut bytes = vec![0; len as usize];
        fill(&mut bytes);
        // SAFETY: `bytes` holds `len` bytes.
        unsafe { crate::page_out(bytes.as_ptr(), ptr, len) };
        true
    }
}

/// Settle the fuel the rules owe for host work, as `wasm.rs` does.
fn settle_fuel(caller: &mut Caller<'_, Host>) -> wasmtime::Result<()> {
    let owed = caller.data_mut().take_pending_fuel();
    if owed == 0 {
        return Ok(());
    }
    let left = caller.get_fuel()?;
    if owed >= left {
        caller.set_fuel(0)?;
        return Err(Trap::OutOfFuel.into());
    }
    caller.set_fuel(left - owed)
}

fn with_host<R>(
    caller: &mut Caller<'_, Host>,
    f: impl FnOnce(&mut Host) -> R,
) -> wasmtime::Result<R> {
    let r = f(caller.data_mut());
    settle_fuel(caller)?;
    Ok(r)
}

fn with_memory<R>(
    caller: &mut Caller<'_, Host>,
    f: impl FnOnce(&mut dyn PageMemory, &mut Host) -> R,
) -> wasmtime::Result<R> {
    let size = crate::io().page_len;
    let r = f(&mut JsMemory { size }, caller.data_mut());
    settle_fuel(caller)?;
    Ok(r)
}

/// Every import of namespace `vy`, as `vy-runtime`'s `wasm.rs` links them.
pub(crate) fn link_imports(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    let m = vy_abi::IMPORT_MODULE;
    linker.func_wrap(m, "abi_version", |_: Caller<'_, Host>| -> i32 {
        host::abi_version()
    })?;
    linker.func_wrap(
        m,
        "log",
        |mut c: Caller<'_, Host>, lvl: i32, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::log(host, mem, lvl, ptr, len))
        },
    )?;
    linker.func_wrap(m, "request_frame", |mut c: Caller<'_, Host>| {
        host::request_frame(c.data_mut())
    })?;
    linker.func_wrap(m, "exit", |mut c: Caller<'_, Host>, code: i32| {
        host::exit(c.data_mut(), code)
    })?;
    linker.func_wrap(
        m,
        "dl_begin",
        |mut c: Caller<'_, Host>| -> wasmtime::Result<i32> { with_host(&mut c, host::dl_begin) },
    )?;
    linker.func_wrap(
        m,
        "dl_end",
        |mut c: Caller<'_, Host>| -> wasmtime::Result<i32> { with_host(&mut c, host::dl_end) },
    )?;
    linker.func_wrap(
        m,
        "dl_rect",
        |mut c: Caller<'_, Host>,
         x: f32,
         y: f32,
         w: f32,
         h: f32,
         radius: f32,
         color: i32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                host::dl_rect(host, x, y, w, h, radius, color)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "dl_text",
        |mut c: Caller<'_, Host>,
         x: f32,
         y: f32,
         w: f32,
         style_id: i32,
         ptr: i32,
         len: i32|
         -> wasmtime::Result<i64> {
            with_memory(&mut c, |mem, host| {
                host::dl_text(host, mem, x, y, w, style_id, ptr, len)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "dl_image",
        |mut c: Caller<'_, Host>,
         x: f32,
         y: f32,
         w: f32,
         h: f32,
         resource_id: i32,
         fit_mode: i32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                host::dl_image(host, x, y, w, h, resource_id, fit_mode)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "dl_sprite",
        |mut c: Caller<'_, Host>,
         x: f32,
         y: f32,
         w: f32,
         h: f32,
         resource_id: i32,
         sx: i32,
         sy: i32,
         sw: i32,
         sh: i32,
         flags: i32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                host::dl_sprite(host, x, y, w, h, resource_id, sx, sy, sw, sh, flags)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "m3_model",
        |mut c: Caller<'_, Host>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::m3_model(host, mem, ptr, len))
        },
    )?;
    linker.func_wrap(
        m,
        "m3_drop",
        |mut c: Caller<'_, Host>, model: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| host::m3_drop(host, model))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_scene",
        |mut c: Caller<'_, Host>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_scene(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_mesh",
        |mut c: Caller<'_, Host>, model: i32, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_mesh(host, mem, model, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_look",
        |mut c: Caller<'_, Host>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_look(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_light",
        |mut c: Caller<'_, Host>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_light(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_glass",
        |mut c: Caller<'_, Host>, model: i32, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_glass(host, mem, model, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_shade",
        |mut c: Caller<'_, Host>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_shade(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_grade",
        |mut c: Caller<'_, Host>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_grade(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_relief",
        |mut c: Caller<'_, Host>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_relief(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_path",
        |mut c: Caller<'_, Host>,
         ptr: i32,
         len: i32,
         color: i32,
         stroke_w: f32|
         -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::dl_path(host, mem, ptr, len, color, stroke_w)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "dl_clip_push",
        |mut c: Caller<'_, Host>,
         x: f32,
         y: f32,
         w: f32,
         h: f32,
         radius: f32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| host::dl_clip_push(host, x, y, w, h, radius))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_clip_pop",
        |mut c: Caller<'_, Host>| -> wasmtime::Result<i32> { with_host(&mut c, host::dl_clip_pop) },
    )?;
    linker.func_wrap(
        m,
        "text_style",
        |mut c: Caller<'_, Host>,
         font_resource_id: i32,
         size_px: f32,
         weight: i32,
         color: i32|
         -> i32 {
            host::text_style(c.data_mut(), font_resource_id, size_px, weight, color)
        },
    )?;
    linker.func_wrap(
        m,
        "text_measure",
        |mut c: Caller<'_, Host>,
         style_id: i32,
         max_w: f32,
         ptr: i32,
         len: i32|
         -> wasmtime::Result<i64> {
            with_memory(&mut c, |mem, host| {
                host::text_measure(host, mem, style_id, max_w, ptr, len)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "text_caret",
        |mut c: Caller<'_, Host>,
         style_id: i32,
         ptr: i32,
         len: i32,
         byte_offset: i32|
         -> wasmtime::Result<i64> {
            with_memory(&mut c, |mem, host| {
                host::text_caret(host, mem, style_id, ptr, len, byte_offset)
            })
        },
    )?;
    linker.func_wrap(m, "key_down", |c: Caller<'_, Host>, code: i32| -> i32 {
        host::key_down(c.data(), code)
    })?;
    linker.func_wrap(
        m,
        "ime_begin",
        |mut c: Caller<'_, Host>, x: f32, y: f32, w: f32, h: f32| -> i32 {
            host::ime_begin(c.data_mut(), x, y, w, h)
        },
    )?;
    linker.func_wrap(m, "ime_end", |mut c: Caller<'_, Host>| -> i32 {
        host::ime_end(c.data_mut())
    })?;
    linker.func_wrap(
        m,
        "pointer_lock",
        |mut c: Caller<'_, Host>, on: i32| -> i32 { host::pointer_lock(c.data_mut(), on) },
    )?;
    linker.func_wrap(
        m,
        "id_sign",
        |mut c: Caller<'_, Host>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::id_sign(host, mem, ptr, len))
        },
    )?;
    for (name, kind) in [
        ("msg_device", MsgKind::Device),
        ("msg_seal", MsgKind::Seal),
        ("msg_open", MsgKind::Open),
    ] {
        linker.func_wrap(
            m,
            name,
            move |mut c: Caller<'_, Host>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
                with_memory(&mut c, |mem, host| {
                    host::msg_request(host, mem, name, kind, ptr, len)
                })
            },
        )?;
    }
    // The ten imports of bilaga K (SPEC-K.2.3 to SPEC-K.2.12).
    linker.func_wrap(
        m,
        "msg_hold",
        |mut c: Caller<'_, Host>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| sealed::msg_hold(host, mem, ptr, len))
        },
    )?;
    linker.func_wrap(
        m,
        "msg_measure",
        |mut c: Caller<'_, Host>, letter: i32, w: f32, look: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| sealed::msg_measure(host, letter, w, look))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_letter",
        |mut c: Caller<'_, Host>,
         letter: i32,
         x: f32,
         y: f32,
         w: f32,
         look: i32,
         color: i32,
         flags: i32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                sealed::dl_letter(host, letter, x, y, w, look, color, flags)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "sem_letter",
        |mut c: Caller<'_, Host>, node: i32, letter: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| sealed::sem_letter(host, node, letter))
        },
    )?;
    linker.func_wrap(
        m,
        "msg_talk",
        |mut c: Caller<'_, Host>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| sealed::msg_talk(host, mem, ptr, len))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_compose",
        |mut c: Caller<'_, Host>,
         talk: i32,
         node: i32,
         x: f32,
         y: f32,
         w: f32,
         h: f32,
         look: i32,
         color: i32,
         max: i32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                sealed::dl_compose(host, talk, node, x, y, w, h, look, color, max)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "dl_find",
        |mut c: Caller<'_, Host>,
         node: i32,
         x: f32,
         y: f32,
         w: f32,
         h: f32,
         look: i32,
         color: i32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                sealed::dl_find(host, node, x, y, w, h, look, color)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "msg_forward",
        |mut c: Caller<'_, Host>, letter: i32, talk: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| sealed::msg_forward(host, letter, talk))
        },
    )?;
    linker.func_wrap(
        m,
        "msg_copy",
        |mut c: Caller<'_, Host>, letter: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| sealed::msg_copy(host, letter))
        },
    )?;
    linker.func_wrap(
        m,
        "msg_drop",
        |mut c: Caller<'_, Host>, handle: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| sealed::msg_drop(host, handle))
        },
    )?;
    linker.func_wrap(
        m,
        "snd_sample",
        |mut c: Caller<'_, Host>, ptr: i32, len: i32, rate: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::snd_sample(host, mem, ptr, len, rate)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "snd_drop",
        |mut c: Caller<'_, Host>, sound: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| host::snd_drop(host, sound))
        },
    )?;
    linker.func_wrap(
        m,
        "snd_play",
        |mut c: Caller<'_, Host>,
         sound: i32,
         left: i32,
         right: i32,
         pitch: i32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                host::snd_play(host, sound, left, right, pitch)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "fetch_begin",
        |mut c: Caller<'_, Host>,
         http_method: i32,
         url_ptr: i32,
         url_len: i32,
         body_ptr: i32,
         body_len: i32|
         -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::fetch_begin(host, mem, http_method, url_ptr, url_len, body_ptr, body_len)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "fetch_poll",
        |mut c: Caller<'_, Host>, req_id: i32| -> i32 { host::fetch_poll(c.data_mut(), req_id) },
    )?;
    linker.func_wrap(
        m,
        "fetch_read",
        |mut c: Caller<'_, Host>, req_id: i32, dst_ptr: i32, max: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::fetch_read(host, mem, req_id, dst_ptr, max)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "fetch_cancel",
        |mut c: Caller<'_, Host>, req_id: i32| -> i32 { host::fetch_cancel(c.data_mut(), req_id) },
    )?;
    linker.func_wrap(
        m,
        "state_put",
        |mut c: Caller<'_, Host>,
         key_ptr: i32,
         key_len: i32,
         val_ptr: i32,
         val_len: i32|
         -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::state_put(host, mem, key_ptr, key_len, val_ptr, val_len)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "state_get",
        |mut c: Caller<'_, Host>,
         key_ptr: i32,
         key_len: i32,
         dst_ptr: i32,
         max: i32|
         -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::state_get(host, mem, key_ptr, key_len, dst_ptr, max)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "state_delete",
        |mut c: Caller<'_, Host>, key_ptr: i32, key_len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::state_delete(host, mem, key_ptr, key_len)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "navigate",
        |mut c: Caller<'_, Host>,
         url_ptr: i32,
         url_len: i32,
         replace: i32|
         -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::navigate(host, mem, url_ptr, url_len, replace)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "link_register",
        |mut c: Caller<'_, Host>,
         id: i32,
         x: f32,
         y: f32,
         w: f32,
         h: f32,
         url_ptr: i32,
         url_len: i32|
         -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::link_register(host, mem, id, x, y, w, h, url_ptr, url_len)
            })
        },
    )?;
    linker.func_wrap(m, "now_ms", |c: Caller<'_, Host>| -> i64 {
        host::now_ms(c.data())
    })?;
    linker.func_wrap(
        m,
        "random",
        |mut c: Caller<'_, Host>, dst_ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::random(host, mem, dst_ptr, len))
        },
    )?;
    linker.func_wrap(
        m,
        "clipboard_read",
        |mut c: Caller<'_, Host>, dst_ptr: i32, max: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::clipboard_read(host, mem, dst_ptr, max)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "clipboard_write",
        |mut c: Caller<'_, Host>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::clipboard_write(host, mem, ptr, len)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "sem_node",
        |mut c: Caller<'_, Host>,
         id: i32,
         parent_id: i32,
         role: i32,
         x: f32,
         y: f32,
         w: f32,
         h: f32,
         ptr: i32,
         len: i32|
         -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::sem_node(host, mem, id, parent_id, role, x, y, w, h, ptr, len)
            })
        },
    )?;

    Ok(())
}
