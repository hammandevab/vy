//! The rules in wasmtime: the client's engine (SPEC-2.1.6, SPEC-4.1.4).
//!
//! The imports are the engine-free functions in [`crate::host`] and
//! [`crate::sealed`]. This file links each of them into a wasmtime
//! [`Linker`] with the ABI's signature, lends them the page's memory as a
//! [`SliceMemory`], and settles the fuel they owe for host work against
//! the store before the call returns to the page.

use crate::host::{self, Host, MsgKind};
use crate::page::{PageMemory, SliceMemory};
use crate::sealed;
use wasmtime::{Caller, Linker, Memory, StoreLimits, Trap};

/// What the wasmtime store holds for one instance: the rules' state, the
/// limits that hold the page to its `memory_max` (SPEC-8.1.3), and the
/// page's memory once it is instantiated.
pub(crate) struct Wasm {
    pub(crate) host: Host,
    pub(crate) limits: StoreLimits,
    pub(crate) memory: Option<Memory>,
}

impl Wasm {
    pub(crate) fn new(host: Host, limits: StoreLimits) -> Self {
        Self {
            host,
            limits,
            memory: None,
        }
    }
}

/// Settle the fuel owed for host work against the store.
///
/// wasmtime checks fuel only at function entries and loop headers, so an
/// import that exhausts it traps `OutOfFuel` itself; the module is unwound
/// exactly as if a wasm instruction had run out, and [`crate::Runtime`]
/// reports `OverBudget`.
fn settle_fuel(caller: &mut Caller<'_, Wasm>) -> wasmtime::Result<()> {
    let owed = caller.data_mut().host.take_pending_fuel();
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

/// Run an import body against the host state, then settle its fuel.
fn with_host<R>(
    caller: &mut Caller<'_, Wasm>,
    f: impl FnOnce(&mut Host) -> R,
) -> wasmtime::Result<R> {
    let r = f(&mut caller.data_mut().host);
    settle_fuel(caller)?;
    Ok(r)
}

/// Lend the module memory and host state together, then settle the fuel.
///
/// The memory handle is stored right after instantiation; the ABI check
/// refuses start functions, so no import can run before that.
fn with_memory<R>(
    caller: &mut Caller<'_, Wasm>,
    f: impl FnOnce(&mut dyn PageMemory, &mut Host) -> R,
) -> wasmtime::Result<R> {
    let r = match caller.data().memory {
        Some(memory) => {
            let (data, wasm) = memory.data_and_store_mut(&mut *caller);
            f(&mut SliceMemory(data), &mut wasm.host)
        }
        None => f(&mut SliceMemory(&mut []), &mut caller.data_mut().host),
    };
    settle_fuel(caller)?;
    Ok(r)
}

/// Define every import of namespace `vy` (SPEC-5.2.1..5.2.13 and the
/// appendices of ABI 1.1 to 1.8).
///
/// The names and signatures are exactly `vy_abi::imports()`; wasmtime checks the
/// signatures when a module is instantiated, and `tests::spec_5_2_all_imports_linked`
/// checks that nothing is missing.
pub(crate) fn link_imports(linker: &mut Linker<Wasm>) -> wasmtime::Result<()> {
    let m = vy_abi::IMPORT_MODULE;
    linker.func_wrap(m, "abi_version", |_: Caller<'_, Wasm>| -> i32 {
        host::abi_version()
    })?;
    linker.func_wrap(
        m,
        "log",
        |mut c: Caller<'_, Wasm>, lvl: i32, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::log(host, mem, lvl, ptr, len))
        },
    )?;
    linker.func_wrap(m, "request_frame", |mut c: Caller<'_, Wasm>| {
        host::request_frame(&mut c.data_mut().host)
    })?;
    linker.func_wrap(m, "exit", |mut c: Caller<'_, Wasm>, code: i32| {
        host::exit(&mut c.data_mut().host, code)
    })?;
    linker.func_wrap(
        m,
        "dl_begin",
        |mut c: Caller<'_, Wasm>| -> wasmtime::Result<i32> { with_host(&mut c, host::dl_begin) },
    )?;
    linker.func_wrap(
        m,
        "dl_end",
        |mut c: Caller<'_, Wasm>| -> wasmtime::Result<i32> { with_host(&mut c, host::dl_end) },
    )?;
    linker.func_wrap(
        m,
        "dl_rect",
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::m3_model(host, mem, ptr, len))
        },
    )?;
    linker.func_wrap(
        m,
        "m3_drop",
        |mut c: Caller<'_, Wasm>, model: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| host::m3_drop(host, model))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_scene",
        |mut c: Caller<'_, Wasm>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_scene(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_mesh",
        |mut c: Caller<'_, Wasm>, model: i32, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_mesh(host, mem, model, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_look",
        |mut c: Caller<'_, Wasm>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_look(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_light",
        |mut c: Caller<'_, Wasm>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_light(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_glass",
        |mut c: Caller<'_, Wasm>, model: i32, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_glass(host, mem, model, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_shade",
        |mut c: Caller<'_, Wasm>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_shade(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_grade",
        |mut c: Caller<'_, Wasm>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_grade(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_relief",
        |mut c: Caller<'_, Wasm>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_relief(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_path",
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>| -> wasmtime::Result<i32> { with_host(&mut c, host::dl_clip_pop) },
    )?;
    linker.func_wrap(
        m,
        "text_style",
        |mut c: Caller<'_, Wasm>,
         font_resource_id: i32,
         size_px: f32,
         weight: i32,
         color: i32|
         -> i32 {
            host::text_style(
                &mut c.data_mut().host,
                font_resource_id,
                size_px,
                weight,
                color,
            )
        },
    )?;
    linker.func_wrap(
        m,
        "text_measure",
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>,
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
    linker.func_wrap(m, "key_down", |c: Caller<'_, Wasm>, code: i32| -> i32 {
        host::key_down(&c.data().host, code)
    })?;
    linker.func_wrap(
        m,
        "ime_begin",
        |mut c: Caller<'_, Wasm>, x: f32, y: f32, w: f32, h: f32| -> i32 {
            host::ime_begin(&mut c.data_mut().host, x, y, w, h)
        },
    )?;
    linker.func_wrap(m, "ime_end", |mut c: Caller<'_, Wasm>| -> i32 {
        host::ime_end(&mut c.data_mut().host)
    })?;
    linker.func_wrap(
        m,
        "pointer_lock",
        |mut c: Caller<'_, Wasm>, on: i32| -> i32 {
            host::pointer_lock(&mut c.data_mut().host, on)
        },
    )?;
    linker.func_wrap(
        m,
        "id_sign",
        |mut c: Caller<'_, Wasm>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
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
            move |mut c: Caller<'_, Wasm>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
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
        |mut c: Caller<'_, Wasm>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| sealed::msg_hold(host, mem, ptr, len))
        },
    )?;
    linker.func_wrap(
        m,
        "msg_measure",
        |mut c: Caller<'_, Wasm>, letter: i32, w: f32, look: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| sealed::msg_measure(host, letter, w, look))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_letter",
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>, node: i32, letter: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| sealed::sem_letter(host, node, letter))
        },
    )?;
    linker.func_wrap(
        m,
        "msg_talk",
        |mut c: Caller<'_, Wasm>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| sealed::msg_talk(host, mem, ptr, len))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_compose",
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>, letter: i32, talk: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| sealed::msg_forward(host, letter, talk))
        },
    )?;
    linker.func_wrap(
        m,
        "msg_copy",
        |mut c: Caller<'_, Wasm>, letter: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| sealed::msg_copy(host, letter))
        },
    )?;
    linker.func_wrap(
        m,
        "msg_drop",
        |mut c: Caller<'_, Wasm>, handle: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| sealed::msg_drop(host, handle))
        },
    )?;
    linker.func_wrap(
        m,
        "snd_sample",
        |mut c: Caller<'_, Wasm>, ptr: i32, len: i32, rate: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::snd_sample(host, mem, ptr, len, rate)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "snd_drop",
        |mut c: Caller<'_, Wasm>, sound: i32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| host::snd_drop(host, sound))
        },
    )?;
    linker.func_wrap(
        m,
        "snd_play",
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>, req_id: i32| -> i32 {
            host::fetch_poll(&mut c.data_mut().host, req_id)
        },
    )?;
    linker.func_wrap(
        m,
        "fetch_read",
        |mut c: Caller<'_, Wasm>, req_id: i32, dst_ptr: i32, max: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::fetch_read(host, mem, req_id, dst_ptr, max)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "fetch_cancel",
        |mut c: Caller<'_, Wasm>, req_id: i32| -> i32 {
            host::fetch_cancel(&mut c.data_mut().host, req_id)
        },
    )?;
    linker.func_wrap(
        m,
        "state_put",
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>, key_ptr: i32, key_len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::state_delete(host, mem, key_ptr, key_len)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "navigate",
        |mut c: Caller<'_, Wasm>,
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
        |mut c: Caller<'_, Wasm>,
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
    linker.func_wrap(m, "now_ms", |c: Caller<'_, Wasm>| -> i64 {
        host::now_ms(&c.data().host)
    })?;
    linker.func_wrap(
        m,
        "random",
        |mut c: Caller<'_, Wasm>, dst_ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::random(host, mem, dst_ptr, len))
        },
    )?;
    linker.func_wrap(
        m,
        "clipboard_read",
        |mut c: Caller<'_, Wasm>, dst_ptr: i32, max: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::clipboard_read(host, mem, dst_ptr, max)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "clipboard_write",
        |mut c: Caller<'_, Wasm>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::clipboard_write(host, mem, ptr, len)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "sem_node",
        |mut c: Caller<'_, Wasm>,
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
