//! The client's engine: wasmtime with fuel (SPEC-2.1.6, SPEC-4.1.4).
//!
//! [`Wasmtime`] is the [`Engine`] a [`crate::Runtime`] runs its page in
//! unless a host brings another. It compiles the page (through the
//! compilation cache, SPEC-9.4.2), holds it to `memory_max` with the
//! store's limits (SPEC-8.1.3), and counts fuel with wasmtime's own price
//! list (SPEC-5.3.3).
//!
//! The imports are the engine-free functions in [`crate::host`] and
//! [`crate::sealed`]. This file links each of them into a wasmtime
//! [`Linker`] with the ABI's signature, lends them the page's memory as a
//! [`SliceMemory`], and settles the fuel they owe for host work against
//! the store before the call returns to the page.

use crate::compile_cache::{self, LoadStats};
use crate::host::{self, Host, MsgKind};
use crate::page::{Engine, Export, PageMemory, SliceMemory, Start};
use crate::{abi_check, sealed, Error, CALL_HARD_LIMIT_FUEL, FUEL_PER_MS, WASM_PAGE_BYTES};
use std::sync::OnceLock;
use wasmtime::{
    Caller, Config, Instance, Linker, Memory, Store, StoreLimits, StoreLimitsBuilder, Trap,
    TypedFunc,
};

/// The wasmtime engine every instance shares: fuel on, no relaxed SIMD,
/// NaNs canonical.
pub(crate) fn engine() -> &'static wasmtime::Engine {
    static ENGINE: OnceLock<wasmtime::Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut config = Config::new();
        config.consume_fuel(true);
        // No threads (SPEC-4.2.3): the `threads` cargo feature is off, so the
        // proposal cannot even be enabled; a module using shared memory fails
        // validation and the ABI check before that.
        //
        // Determinism (SPEC-2.1.5): relaxed SIMD instructions are allowed to
        // give different results on x86_64 and AArch64, so the proposal is
        // off (the ABI check refuses such modules with the same feature set,
        // see `abi_check::features`). NaN bit patterns are canonicalised so a
        // module cannot observe which CPU produced a NaN.
        config.wasm_relaxed_simd(false);
        config.cranelift_nan_canonicalization(true);
        wasmtime::Engine::new(&config).expect("wasmtime engine")
    })
}

/// The six exports (SPEC-5.1), typed.
struct Exports {
    init: TypedFunc<(i32, i32, i32, f32), i32>,
    frame: TypedFunc<i32, i32>,
    event: TypedFunc<(i32, i32, i32, i32, i32), i32>,
    resize: TypedFunc<(i32, i32, f32), ()>,
    suspend: TypedFunc<(), i32>,
    alloc: TypedFunc<i32, i32>,
}

impl Exports {
    fn get(instance: &Instance, store: &mut Store<Wasm>) -> Result<Self, Error> {
        fn get<P, R>(
            instance: &Instance,
            store: &mut Store<Wasm>,
            name: &str,
        ) -> Result<TypedFunc<P, R>, Error>
        where
            P: wasmtime::WasmParams,
            R: wasmtime::WasmResults,
        {
            instance
                .get_typed_func::<P, R>(&mut *store, name)
                .map_err(|e| Error::Instantiate(format!("{name}: {e}")))
        }
        Ok(Self {
            init: get(instance, store, "vy_init")?,
            frame: get(instance, store, "vy_frame")?,
            event: get(instance, store, "vy_event")?,
            resize: get(instance, store, "vy_resize")?,
            suspend: get(instance, store, "vy_suspend")?,
            alloc: get(instance, store, "vy_alloc")?,
        })
    }
}

/// The client's engine: one page compiled and instantiated in wasmtime.
pub struct Wasmtime {
    store: Store<Wasm>,
    exports: Exports,
    /// How the compiled module was obtained (SPEC-13.1.4).
    pub(crate) load_stats: LoadStats,
    /// The serialized module of a load that compiled under
    /// [`crate::CompileCache::Host`], until the host takes it.
    pub(crate) code: Option<Vec<u8>>,
    /// The instance, for a test that reads more than the six exports.
    #[cfg(test)]
    instance: Instance,
}

impl Wasmtime {
    /// Compile the checked page and instantiate it with every `vy` import
    /// linked, its memory capped at `memory_max_pages`. Nothing in the
    /// module runs yet.
    pub(crate) fn start(start: Start<'_>) -> Result<Self, Error> {
        Self::start_linked(start, link_imports)
    }

    /// As [`Wasmtime::start`], with the imports linked through
    /// [`crate::imports`], the table an engine that is not wasmtime calls
    /// them by: for a test that the table is what the client links.
    #[cfg(test)]
    pub(crate) fn start_by_table(start: Start<'_>) -> Result<Self, Error> {
        Self::start_linked(start, link_table)
    }

    fn start_linked(
        start: Start<'_>,
        link: fn(&mut Linker<Wasm>) -> wasmtime::Result<()>,
    ) -> Result<Self, Error> {
        let Start {
            wasm,
            memory_max_pages: pages,
            host,
            compile_cache: cache,
        } = start;
        let engine = engine();
        let (module, load_stats, code) = compile_cache::module(engine, wasm, cache)?;
        let limits = StoreLimitsBuilder::new()
            .memory_size((u64::from(pages) * WASM_PAGE_BYTES) as usize)
            .memories(1)
            .tables(1)
            .instances(1)
            .build();
        let mut store = Store::new(engine, Wasm::new(host, limits));
        store.limiter(|wasm| &mut wasm.limits);
        store
            .set_fuel(CALL_HARD_LIMIT_FUEL)
            .map_err(|e| Error::Instantiate(e.to_string()))?;

        let mut linker: Linker<Wasm> = Linker::new(engine);
        link(&mut linker).map_err(|e| Error::Instantiate(e.to_string()))?;
        let instance = linker
            .instantiate(&mut store, &module)
            .map_err(|e| Error::Instantiate(e.to_string()))?;
        let memory = instance
            .get_memory(&mut store, abi_check::MEMORY_EXPORT)
            .ok_or_else(|| Error::Instantiate("no exported memory".into()))?;
        store.data_mut().memory = Some(memory);

        let exports = Exports::get(&instance, &mut store)?;
        Ok(Self {
            store,
            exports,
            load_stats,
            code,
            #[cfg(test)]
            instance,
        })
    }

    /// The page's memory as it is now.
    pub(crate) fn memory_bytes(&self) -> &[u8] {
        match self.store.data().memory {
            Some(memory) => memory.data(&self.store),
            None => &[],
        }
    }

    /// The size of the page's memory in pages.
    pub(crate) fn memory_pages(&self) -> u64 {
        let memory = self.store.data().memory.expect("memory");
        memory.size(&self.store)
    }

    /// The value of an exported `i64` global, for a test.
    #[cfg(test)]
    pub(crate) fn global_i64(&mut self, name: &str) -> Option<i64> {
        let global = self.instance.get_global(&mut self.store, name)?;
        global.get(&mut self.store).i64()
    }
}

impl Engine for Wasmtime {
    type Memory<'a> = SliceMemory<'a>;

    fn host(&self) -> &Host {
        &self.store.data().host
    }

    fn host_mut(&mut self) -> &mut Host {
        &mut self.store.data_mut().host
    }

    fn call(&mut self, export: Export) -> Result<(i32, u64), (Error, u64)> {
        self.store
            .set_fuel(CALL_HARD_LIMIT_FUEL)
            .map_err(|e| (Error::Trap(e.to_string()), 0))?;
        let (store, exports) = (&mut self.store, &self.exports);
        let result = match export {
            Export::Init {
                abi_minor,
                width,
                height,
                scale,
            } => exports
                .init
                .call(&mut *store, (abi_minor, width, height, scale)),
            Export::Frame { dt_ms } => exports.frame.call(&mut *store, dt_ms),
            Export::Event { kind, a, b, c, d } => {
                exports.event.call(&mut *store, (kind, a, b, c, d))
            }
            Export::Resize {
                width,
                height,
                scale,
            } => exports
                .resize
                .call(&mut *store, (width, height, scale))
                .map(|()| 0),
            Export::Suspend => exports.suspend.call(&mut *store, ()),
            Export::Alloc { len } => exports.alloc.call(&mut *store, len),
        };
        let left = self.store.get_fuel().unwrap_or(0);
        let used = CALL_HARD_LIMIT_FUEL - left;
        match result {
            Ok(r) => Ok((r, used)),
            Err(e) => {
                let err = match e.downcast_ref::<Trap>() {
                    Some(Trap::OutOfFuel) => Error::OverBudget {
                        used_ms: used.div_ceil(FUEL_PER_MS) as u32,
                    },
                    _ => Error::Trap(e.to_string()),
                };
                Err((err, used))
            }
        }
    }

    fn memory(&mut self) -> SliceMemory<'_> {
        match self.store.data().memory {
            Some(memory) => SliceMemory(memory.data_mut(&mut self.store)),
            None => SliceMemory(&mut []),
        }
    }
}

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
            let spent = |c: &Caller<'_, Wasm>| CALL_HARD_LIMIT_FUEL - c.get_fuel().unwrap_or(0);
            let called = spent(&c);
            let r = with_memory(&mut c, |mem, host| host::log(host, mem, lvl, ptr, len));
            let back = spent(&c);
            if let Some(mark) = c.data_mut().host.new_mark() {
                (mark.called, mark.back) = (called, back);
            }
            r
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
        "dl_picture",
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
         tint: i32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                host::dl_picture(host, x, y, w, h, resource_id, sx, sy, sw, sh, tint)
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
        "m3_skin",
        |mut c: Caller<'_, Wasm>, ptr: i32, len: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::m3_skin(host, mem, ptr, len))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_bend",
        |mut c: Caller<'_, Wasm>, model: i32, ptr: i32, joints: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::dl_bend(host, mem, model, ptr, joints)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "dl_sparks",
        |mut c: Caller<'_, Wasm>, ptr: i32, count: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_sparks(host, mem, ptr, count))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_trail",
        |mut c: Caller<'_, Wasm>, ptr: i32, count: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_trail(host, mem, ptr, count))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_toon",
        |mut c: Caller<'_, Wasm>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_toon(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_focus",
        |mut c: Caller<'_, Wasm>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_focus(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_rim",
        |mut c: Caller<'_, Wasm>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_rim(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_matter",
        |mut c: Caller<'_, Wasm>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_matter(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_cut",
        |mut c: Caller<'_, Wasm>, image: i32, edge: f32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| host::dl_cut(host, image, edge))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_far",
        |mut c: Caller<'_, Wasm>,
         x: f32,
         y: f32,
         z: f32,
         radius: f32,
         reach: f32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| host::dl_far(host, x, y, z, radius, reach))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_sheer",
        |mut c: Caller<'_, Wasm>, image: i32, amount: f32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| host::dl_sheer(host, image, amount))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_clouds",
        |mut c: Caller<'_, Wasm>,
         image: i32,
         scale: f32,
         x: f32,
         z: f32,
         strength: f32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| {
                host::dl_clouds(host, image, scale, x, z, strength)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "dl_wind",
        |mut c: Caller<'_, Wasm>,
         image: i32,
         x: f32,
         z: f32,
         phase: f32|
         -> wasmtime::Result<i32> {
            with_host(&mut c, |host| host::dl_wind(host, image, x, z, phase))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_mirror",
        |mut c: Caller<'_, Wasm>, height: f32, ripple: f32| -> wasmtime::Result<i32> {
            with_host(&mut c, |host| host::dl_mirror(host, height, ripple))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_air",
        |mut c: Caller<'_, Wasm>, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_air(host, mem, ptr))
        },
    )?;
    linker.func_wrap(
        m,
        "dl_many",
        |mut c: Caller<'_, Wasm>, model: i32, ptr: i32, count: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::dl_many(host, mem, model, ptr, count)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "dl_water",
        |mut c: Caller<'_, Wasm>, model: i32, ptr: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::dl_water(host, mem, model, ptr))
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
        "res_read",
        |mut c: Caller<'_, Wasm>,
         id: i32,
         at: i32,
         dst_ptr: i32,
         max: i32|
         -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| {
                host::res_read(host, mem, id, at, dst_ptr, max)
            })
        },
    )?;
    linker.func_wrap(
        m,
        "res_ready",
        |mut c: Caller<'_, Wasm>, id: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |_, host| host::res_ready(host, id))
        },
    )?;
    linker.func_wrap(
        m,
        "snd_open",
        |mut c: Caller<'_, Wasm>, id: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |_, host| host::snd_open(host, id))
        },
    )?;
    linker.func_wrap(
        m,
        "snd_scene",
        |mut c: Caller<'_, Wasm>, ptr: i32, count: i32| -> wasmtime::Result<i32> {
            with_memory(&mut c, |mem, host| host::snd_scene(host, mem, ptr, count))
        },
    )?;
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

/// Every import linked through [`crate::imports`], with the signature of
/// `vy_abi::imports()`, its arguments passed as bits and the fuel settled
/// as [`link_imports`] does.
#[cfg(test)]
fn link_table(linker: &mut Linker<Wasm>) -> wasmtime::Result<()> {
    use wasmtime::{FuncType, Val, ValType};
    let ty = |t: &vy_abi::Ty| match t {
        vy_abi::Ty::I32 => ValType::I32,
        vy_abi::Ty::I64 => ValType::I64,
        vy_abi::Ty::F32 => ValType::F32,
    };
    for (sig, _) in vy_abi::imports() {
        let (index, _) = crate::imports::import(sig.name)
            .ok_or_else(|| wasmtime::Error::msg(format!("{} not in the table", sig.name)))?;
        let func = FuncType::new(
            engine(),
            sig.params.iter().map(ty),
            sig.result.iter().map(ty),
        );
        linker.func_new(
            vy_abi::IMPORT_MODULE,
            sig.name,
            func,
            move |mut c, params, results| {
                let args: Vec<u64> = params
                    .iter()
                    .map(|v| match v {
                        Val::I32(x) => *x as u32 as u64,
                        Val::I64(x) => *x as u64,
                        Val::F32(bits) => u64::from(*bits),
                        _ => unreachable!("vy has only i32, i64 and f32"),
                    })
                    .collect();
                let rule = &crate::imports::imports()[index];
                let r = with_memory(&mut c, |mem, host| (rule.call)(host, mem, &args))?;
                if let Some(slot) = results.first_mut() {
                    *slot = match sig.result {
                        Some(vy_abi::Ty::I64) => Val::I64(r as i64),
                        _ => Val::I32(r as u32 as i32),
                    };
                }
                Ok(())
            },
        )?;
    }
    Ok(())
}
