//! W0 of docs/webb: the client's rules for the imports, its display list
//! and its drawing, compiled to wasm32 for a web page whose JavaScript runs
//! the page's module (`web/vy-webb.mjs`).
//!
//! Three things are here, one per question of W0 (docs/webb/W0.md):
//!
//! 1. [`instrument`]: the page's module rewritten so that it counts the
//!    fuel the client counts.
//! 2. `vy-render`, unchanged, drawing the display list into RGBA for a
//!    canvas.
//! 3. The client's rules for the imports, `crates/vy-runtime/src/host.rs`
//!    with `sealed.rs`, `rng.rs` and `abi_check.rs`, compiled here
//!    *unchanged* through `#[path]`. They name six things of wasmtime;
//!    `wasmtime/` gives those six for a page in a browser. What the rules
//!    take from vy-runtime's `lib.rs` through `crate::` is below, copied.
//!
//! JavaScript talks to this module through plain exports (`webb_*`) and
//! two imports (`webb.page_in`, `webb.page_out`) that copy bytes between
//! the page's memory and this module's copy of it. No wasm-bindgen.
#![allow(clippy::missing_safety_doc)]

pub mod instrument;

// The client's rules, as they are in the repository. They are written for
// vy-runtime, where much of them is used by `lib.rs` (the `Runtime`), so
// what this prov does not use is not dead in the client.
#[path = "../../../crates/vy-runtime/src/abi_check.rs"]
#[allow(dead_code)]
pub mod abi_check;
#[path = "../../../crates/vy-runtime/src/host.rs"]
#[allow(dead_code, clippy::all)]
pub mod host;
#[path = "../../../crates/vy-runtime/src/rng.rs"]
#[allow(dead_code, clippy::all)]
mod rng;
#[path = "../../../crates/vy-runtime/src/sealed.rs"]
#[allow(dead_code, clippy::all)]
mod sealed;

pub use host::{
    CannedResponse, Capabilities, IdGrant, LogSource, Storage, GESTURE_WINDOW_MS, HEADLESS_FRAME_MS,
};
pub use rng::RandomSource;
pub use sealed::Sealing;
pub use vy_render::Resource;

use std::cell::{RefCell, UnsafeCell};
use vy_abi::limits;
use wasmtime::{Caller, Import, Linker, Memory, StoreLimits, Trap};

// ---------------------------------------------------------------------------
// What host.rs and abi_check.rs name through `crate::`, copied from
// crates/vy-runtime/src/lib.rs (the values must stay the client's: the fuel
// test compares the two counts, docs/webb/W0.md).

/// Fuel units per millisecond of logical time (SPEC-5.3.3).
pub const FUEL_PER_MS: u64 = 1_000_000;
/// Fuel per byte of host work inside an import.
pub const FUEL_PER_HOST_BYTE: u64 = 32;
/// Fuel per byte a `dl_*` call reads or writes for the display list.
pub const FUEL_PER_DRAW_BYTE: u64 = 8;
/// Fuel per byte of a model `m3_model` reads.
pub const FUEL_PER_MODEL_BYTE: u64 = 4;
/// Fuel per byte of a sound `snd_sample` reads.
pub const FUEL_PER_SOUND_BYTE: u64 = 4;
/// Fuel per triangle a `dl_mesh` puts in the list.
pub const FUEL_PER_TRIANGLE: u64 = 8;
/// Soft budget for one `vy_frame`: 8 ms of logical time.
pub const FRAME_BUDGET_FUEL: u64 = limits::FRAME_BUDGET_MS as u64 * FUEL_PER_MS;
/// Hard limit at which a call into the module is aborted: eight budgets.
pub const CALL_HARD_LIMIT_FUEL: u64 = 8 * FRAME_BUDGET_FUEL;

/// Where the clock comes from (vy-runtime `ClockSource`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClockSource {
    /// Completed frames × 16 ms.
    #[default]
    Headless,
    /// Set by the host.
    External,
}

/// How `fetch_begin` is served (vy-runtime `Transport`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Transport {
    /// Canned responses only.
    #[default]
    Canned,
    /// Queued for the host.
    External,
}

/// vy-runtime's compilation cache; nothing to cache here.
#[derive(Clone, Copy, Debug, Default)]
pub struct CompileCache;

/// What the ABI check refuses with (vy-runtime `Error::Invalid`).
#[derive(Debug)]
pub enum Error {
    /// Not valid WebAssembly.
    Invalid(String),
}

/// Per-instance settings (vy-runtime `Options`, field for field: host.rs
/// takes it apart in `Host::new`).
pub struct Options {
    /// Minor ABI version the manifest declares.
    pub abi_minor: u32,
    /// Largest linear memory in pages.
    pub memory_max_pages: u32,
    /// Granted capabilities.
    pub capabilities: Capabilities,
    /// Package resources.
    pub resources: Vec<Resource>,
    /// Storage from an earlier visit.
    pub storage: Storage,
    /// Storage quota.
    pub storage_quota_bytes: u64,
    /// Canned fetch responses.
    pub fetch: Vec<CannedResponse>,
    /// Origins the manifest lists under `net`.
    pub net_origins: Vec<String>,
    /// The clipboard.
    pub clipboard: Option<Vec<u8>>,
    /// Compilation cache (unused).
    pub compile_cache: CompileCache,
    /// The clock.
    pub clock: ClockSource,
    /// The random source.
    pub random: RandomSource,
    /// Fetch transport.
    pub transport: Transport,
    /// Whether `navigate` is carried out.
    pub navigation: bool,
    /// Identity grant.
    pub identity: IdGrant,
    /// Brev grant.
    pub messaging: IdGrant,
    /// Sealed text.
    pub sealing: Sealing,
}

// ---------------------------------------------------------------------------
// The page: host state, rules, and the copy of the page's memory.

/// Which arguments of an import name bytes in the page's memory: pairs of
/// parameter indices (pointer, length) that the rule reads, and that it
/// writes.
#[derive(Clone, Default)]
struct Roles {
    reads: Vec<(usize, usize)>,
    writes: Vec<(usize, usize)>,
}

/// The roles from the ABI table's parameter names (`ptr`/`len`,
/// `url_ptr`/`url_len`, `dst_ptr`/`max`). `None` for an import that reads
/// a structure from a lone pointer (the 3D layer, among others): not in W0.
fn roles_of(name: &str) -> Option<Roles> {
    let sig = vy_abi::import(name)?;
    let names: Vec<&str> = sig
        .args
        .split(',')
        .filter_map(|a| a.split(':').next())
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .collect();
    let find = |n: &str| names.iter().position(|x| *x == n);
    let mut roles = Roles::default();
    for (i, n) in names.iter().enumerate() {
        let Some(base) = n.strip_suffix("ptr") else {
            continue;
        };
        if base == "dst_" {
            let len = find("max").or_else(|| find("len"))?;
            roles.writes.push((i, len));
        } else {
            let len = find(&format!("{base}len"))?;
            roles.reads.push((i, len));
        }
    }
    Some(roles)
}

struct Page {
    host: host::Host,
    rules: Vec<Import<host::Host>>,
    roles: Vec<Option<Roles>>,
    /// As large as the page's memory; holds the bytes the current call names.
    mirror: Vec<u8>,
    frames: u64,
    last_frame_at: i64,
    dt_reset: bool,
    image: Option<vy_render::RgbaImage>,
    raster: Option<vy_render::RasterReport>,
}

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
}

/// The block JavaScript and this module share: arguments in, result out,
/// fuel left, the page's memory size.
#[repr(C)]
pub struct Io {
    /// Arguments of the import being called, as bits; the result in `[0]`.
    pub args: [u64; 16],
    /// Fuel left, before and after the call.
    pub fuel: u64,
    /// The page's memory in bytes.
    pub page_len: u32,
    /// Bytes in [`out`] after a call that writes it.
    pub out_len: u32,
    /// Where they are.
    pub out_ptr: u32,
}

struct Shared<T>(UnsafeCell<T>);
// SAFETY: wasm32 without threads; JavaScript and this module take turns.
unsafe impl<T> Sync for Shared<T> {}

static IO: Shared<Io> = Shared(UnsafeCell::new(Io {
    args: [0; 16],
    fuel: 0,
    page_len: 0,
    out_len: 0,
    out_ptr: 0,
}));
static OUT: Shared<Vec<u8>> = Shared(UnsafeCell::new(Vec::new()));

fn io() -> &'static mut Io {
    // SAFETY: single-threaded; no reference outlives an export call.
    unsafe { &mut *IO.0.get() }
}

/// Hand `bytes` to JavaScript through [`Io::out_ptr`] and [`Io::out_len`].
fn out(bytes: Vec<u8>) {
    // SAFETY: as `io`.
    let buf = unsafe { &mut *OUT.0.get() };
    *buf = bytes;
    let io = io();
    io.out_ptr = buf.as_ptr() as u32;
    io.out_len = buf.len() as u32;
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "webb")]
extern "C" {
    /// Copy `len` bytes at `page_ptr` in the page's memory to `dst` here.
    fn page_in(page_ptr: u32, len: u32, dst: *mut u8);
    /// Copy `len` bytes at `src` here to `page_ptr` in the page's memory.
    fn page_out(src: *const u8, page_ptr: u32, len: u32);
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn page_in(_: u32, _: u32, _: *mut u8) {}
#[cfg(not(target_arch = "wasm32"))]
unsafe fn page_out(_: *const u8, _: u32, _: u32) {}

/// The range `(ptr, len)` names within a memory of `size` bytes, cut at
/// its end; `None` when it is empty or starts outside.
fn range(ptr: u64, len: u64, size: usize) -> Option<(usize, usize)> {
    let (ptr, len) = (ptr as u32 as i32, len as u32 as i32);
    if ptr < 0 || len <= 0 || ptr as usize >= size {
        return None;
    }
    let end = (ptr as usize).saturating_add(len as usize).min(size);
    Some((ptr as usize, end - ptr as usize))
}

fn with_page<R>(f: impl FnOnce(&mut Page) -> R) -> Option<R> {
    PAGE.with(|p| p.borrow_mut().as_mut().map(f))
}

// ---------------------------------------------------------------------------
// Exports.

/// The shared block.
#[no_mangle]
pub extern "C" fn webb_io() -> *mut Io {
    IO.0.get()
}

/// `len` bytes for JavaScript to write into.
#[no_mangle]
pub extern "C" fn webb_alloc(len: u32) -> *mut u8 {
    let mut v = vec![0u8; len as usize];
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// Give back what [`webb_alloc`] gave.
#[no_mangle]
pub unsafe extern "C" fn webb_free(ptr: *mut u8, len: u32) {
    drop(Vec::from_raw_parts(ptr, len as usize, len as usize));
}

/// The client's minor ABI version, for `vy_init`.
#[no_mangle]
pub extern "C" fn webb_abi_minor() -> i32 {
    vy_abi::ABI_MINOR as i32
}

/// Check the page's module against the ABI (the client's `abi_check.rs`),
/// rewrite it ([`instrument`]) and make the host state, as the headless
/// client makes it: no capabilities, the headless clock and random
/// source. 0 and the new module in `out`, or -1 and why in `out`.
#[no_mangle]
pub unsafe extern "C" fn webb_load(ptr: *const u8, len: u32, memory_max: u32, nan: u32) -> i32 {
    let wasm = std::slice::from_raw_parts(ptr, len as usize);
    match load(wasm, memory_max, nan != 0) {
        Ok(bytes) => {
            out(bytes);
            0
        }
        Err(e) => {
            out(e.into_bytes());
            -1
        }
    }
}

fn load(wasm: &[u8], memory_max: u32, nan: bool) -> Result<Vec<u8>, String> {
    let mut report = abi_check::check_abi_bytes(wasm).map_err(|Error::Invalid(e)| e)?;
    report.newer_than(vy_abi::ABI_MINOR);
    if !report.ok() {
        return Err(report.problems.join("\n"));
    }
    let rewritten = instrument::instrument(wasm, memory_max, nan)?;
    let mut linker = Linker::new();
    host::link_imports(&mut linker).map_err(|e| e.to_string())?;
    let rules = linker.into_imports();
    let roles = rules.iter().map(|r| roles_of(&r.name)).collect();
    let options = Options {
        abi_minor: vy_abi::ABI_MINOR,
        memory_max_pages: memory_max,
        capabilities: Capabilities::default(),
        resources: Vec::new(),
        storage: Storage::new(),
        storage_quota_bytes: host::DEFAULT_STORAGE_QUOTA_BYTES,
        fetch: Vec::new(),
        net_origins: Vec::new(),
        clipboard: None,
        compile_cache: CompileCache,
        clock: ClockSource::Headless,
        random: RandomSource::default(),
        transport: Transport::Canned,
        navigation: false,
        identity: IdGrant::Off,
        messaging: IdGrant::Off,
        sealing: Sealing::Plain,
    };
    let mut host = host::Host::new(StoreLimits, options);
    host.memory = Some(Memory);
    PAGE.with(|p| {
        *p.borrow_mut() = Some(Page {
            host,
            rules,
            roles,
            mirror: Vec::new(),
            frames: 0,
            last_frame_at: 0,
            dt_reset: true,
            image: None,
            raster: None,
        })
    });
    Ok(rewritten.wasm)
}

/// The rule for `vy.<name>`: its index, with its signature in `out`
/// (`params>result`, [`wasmtime::Ty::letter`]); -1 for a name the rules do
/// not define, -2 for one W0 cannot copy the memory of.
#[no_mangle]
pub unsafe extern "C" fn webb_import(ptr: *const u8, len: u32) -> i32 {
    let name = std::str::from_utf8(std::slice::from_raw_parts(ptr, len as usize)).unwrap_or("");
    with_page(|p| {
        let Some(i) = p
            .rules
            .iter()
            .position(|r| r.module == vy_abi::IMPORT_MODULE && r.name == name)
        else {
            return -1;
        };
        if p.roles[i].is_none() {
            return -2;
        }
        out(p.rules[i].sig.letters().into_bytes());
        i as i32
    })
    .unwrap_or(-1)
}

/// Run rule `index` with the arguments and fuel in [`Io`]: 0 and the
/// result in `args[0]`, 1 when the fuel ran out (the page must trap), 2
/// for another error (in `out`).
#[no_mangle]
pub extern "C" fn webb_call(index: u32) -> i32 {
    let io = io();
    with_page(|p| {
        let i = index as usize;
        let Some(roles) = p.roles.get(i).cloned().flatten() else {
            out(b"no such rule".to_vec());
            return 2;
        };
        let size = io.page_len as usize;
        p.mirror.resize(size, 0);
        let base = p.mirror.as_mut_ptr();
        for &(ptr, len) in roles.reads.iter().chain(&roles.writes) {
            if let Some((at, n)) = range(io.args[ptr], io.args[len], size) {
                // SAFETY: `at + n <= size`, the mirror's length.
                unsafe { page_in(at as u32, n as u32, base.add(at)) };
            }
        }
        let caller = Caller::new(&mut p.host, &mut p.mirror, &mut io.fuel);
        let n = p.rules[i].sig.params.len();
        match (p.rules[i].body)(caller, &io.args[..n]) {
            Ok(v) => {
                let base = p.mirror.as_ptr();
                for &(ptr, len) in &roles.writes {
                    if let Some((at, n)) = range(io.args[ptr], io.args[len], size) {
                        // SAFETY: as above.
                        unsafe { page_out(base.add(at), at as u32, n as u32) };
                    }
                }
                io.args[0] = v;
                0
            }
            Err(e) if e.trap() == Some(Trap::OutOfFuel) => 1,
            Err(e) => {
                out(e.to_string().into_bytes());
                2
            }
        }
    })
    .unwrap_or(2)
}

/// After `vy_init` returned 0: the first frame is wanted, with `dt_ms` 0
/// (vy-runtime `Runtime::init`).
#[no_mangle]
pub extern "C" fn webb_after_init() {
    with_page(|p| {
        p.host.wants_frame = true;
        p.dt_reset = true;
    });
}

/// Before `vy_frame`: its `dt_ms` from the headless clock, and the host
/// state a frame starts from (vy-runtime `Runtime::frame` and
/// `run_frame`).
#[no_mangle]
pub extern "C" fn webb_frame_begin() -> i32 {
    with_page(|p| {
        let now = p.host.clock_ms;
        let dt = if p.dt_reset {
            0
        } else {
            i32::try_from(now - p.last_frame_at).unwrap_or(i32::MAX)
        };
        p.dt_reset = false;
        p.last_frame_at = now;
        let host = &mut p.host;
        host.wants_frame = false;
        host.sounds.plays = 0;
        host.clear_sem();
        if host.dl.is_open() {
            host.log(
                LogSource::Host,
                vy_abi::level::WARN,
                "display list left open before vy_frame; list closed by host".into(),
            );
            let _ = host.dl.end();
        }
        dt
    })
    .unwrap_or(0)
}

/// After `vy_frame` (`ok` 1 when it returned): the clock moves on, and a
/// list left open is closed.
#[no_mangle]
pub extern "C" fn webb_frame_end(ok: u32) {
    with_page(|p| {
        p.frames += 1;
        p.host.clock_ms = p.frames as i64 * HEADLESS_FRAME_MS;
        if ok != 0 && p.host.dl.is_open() {
            p.host.log(
                LogSource::Host,
                vy_abi::level::WARN,
                "vy_frame returned without dl_end; list closed by host".into(),
            );
            let _ = p.host.dl.end();
        }
    });
}

/// Before `vy_event`: what the client's `Runtime::event` notes first (a
/// press, a gesture, the keys held, SPEC-5.2.6, SPEC-5.2.12). 0 to deliver
/// the event, -1 for one whose handling in the client is more than this
/// (Tab and a pointer press move the host's focus, SPEC-10.3.1): not in W0.
#[no_mangle]
pub extern "C" fn webb_event_begin(kind: i32, a: i32, c: i32) -> i32 {
    use vy_abi::{event, key};
    with_page(|p| {
        let host = &mut p.host;
        if kind == event::POINTER_DOWN
            || (matches!(kind, event::KEY_DOWN | event::KEY_UP) && a == key::TAB)
        {
            return -1;
        }
        if kind == event::KEY_DOWN && c == 0 {
            host.press_ms = Some(host.clock_ms);
            host.pressed_since_release = true;
            host.sounds.pressed = true;
            host.id_press_ms = Some(host.clock_ms);
            host.msg_press_ms = Some(host.clock_ms);
        }
        if matches!(
            kind,
            event::POINTER_UP | event::KEY_DOWN | event::KEY_UP | event::TEXT_INPUT
        ) {
            host.last_gesture_ms = Some(host.clock_ms);
        }
        match kind {
            event::KEY_DOWN if !host.keys_down.contains(&a) => host.keys_down.push(a),
            event::KEY_UP => host.keys_down.retain(|k| *k != a),
            _ => {}
        }
        0
    })
    .unwrap_or(-1)
}

/// After `vy_event` returned `result`: anything but 0 wants a frame
/// (SPEC-5.1.3).
#[no_mangle]
pub extern "C" fn webb_event_end(result: i32) {
    with_page(|p| {
        if result != 0 {
            p.host.wants_frame = true;
        }
    });
}

/// 1 when the page wants a frame.
#[no_mangle]
pub extern "C" fn webb_wants_frame() -> i32 {
    with_page(|p| i32::from(p.host.wants_frame)).unwrap_or(0)
}

/// The display list of the last frame: its bytes in `out`.
#[no_mangle]
pub extern "C" fn webb_display_list() -> u32 {
    with_page(|p| {
        let bytes = p.host.dl.bytes().to_vec();
        let n = bytes.len() as u32;
        out(bytes);
        n
    })
    .unwrap_or(0)
}

/// Draw the last frame's display list at `width` × `height` physical
/// pixels with vy-render's reference (`vy_render::render`, as
/// `vy-cli render` and the conformance suite do). 0, or -1 with why in
/// `out`.
#[no_mangle]
pub extern "C" fn webb_render(width: u32, height: u32, scale: f32) -> i32 {
    with_page(|p| {
        let host = &mut p.host;
        match vy_render::render(
            host.dl.bytes(),
            width,
            height,
            scale,
            &mut host.text,
            &host.images,
        ) {
            Ok(r) => {
                p.raster = Some(r.report);
                p.image = Some(r.image);
                0
            }
            Err(e) => {
                out(e.to_string().into_bytes());
                -1
            }
        }
    })
    .unwrap_or(-1)
}

/// The last image's RGBA bytes, row by row from the top.
#[no_mangle]
pub extern "C" fn webb_pixels() -> *const u8 {
    with_page(|p| {
        p.image
            .as_ref()
            .map_or(std::ptr::null(), |i| i.data.as_ptr())
    })
    .unwrap_or(std::ptr::null())
}

/// The text styles the page registered, in order: per style its font
/// (`i32`), size (`f32`), requested weight (`u16`, padded to 4) and colour
/// (`u32`), little-endian, in `out`. Enough for another text engine to
/// draw the page's display list (`examples/raster.rs`).
#[no_mangle]
pub extern "C" fn webb_styles() -> u32 {
    with_page(|p| {
        let text = &p.host.text;
        let n = text.style_count();
        let mut bytes = Vec::with_capacity(n * 16);
        for id in 1..=n as u16 {
            if let Some(s) = text.get_style(id) {
                bytes.extend_from_slice(&s.font.to_le_bytes());
                bytes.extend_from_slice(&s.size_px.to_le_bytes());
                bytes.extend_from_slice(&u32::from(s.weight).to_le_bytes());
                bytes.extend_from_slice(&s.color.to_le_bytes());
            }
        }
        out(bytes);
        n as u32
    })
    .unwrap_or(0)
}

thread_local! {
    static BENCH: RefCell<Option<(vy_render::TextEngine, vy_render::bench::Frame)>> =
        const { RefCell::new(None) };
}

/// Make SPEC-13.2.1's frame, `vy_render::bench::frame_2000`, for a
/// `width` × `height` window, as `vy-cli bench` makes it for
/// `raster.ops-2000`.
#[no_mangle]
pub extern "C" fn webb_bench_prepare(width: f32, height: f32) {
    let mut text = vy_render::TextEngine::new();
    let frame = vy_render::bench::frame_2000(&mut text, width, height);
    BENCH.with(|b| *b.borrow_mut() = Some((text, frame)));
}

/// Draw that frame once; the raster report's units, or -1.
#[no_mangle]
pub extern "C" fn webb_bench_render(width: u32, height: u32, scale: f32) -> i64 {
    BENCH.with(|b| {
        let mut b = b.borrow_mut();
        let Some((text, frame)) = b.as_mut() else {
            return -1;
        };
        match vy_render::render(&frame.list, width, height, scale, text, &frame.images) {
            Ok(r) => r.report.units as i64,
            Err(_) => -1,
        }
    })
}

/// Facts about the page as one line of JSON in `out`: frames, clock, the
/// raster report, logs.
#[no_mangle]
pub extern "C" fn webb_info() {
    let json = with_page(|p| {
        let logs: Vec<String> = p
            .host
            .log
            .iter()
            .map(|l| format!("{:?} {}: {}", l.source, l.level, l.message))
            .collect();
        let raster = p.raster.as_ref().map_or("null".to_string(), |r| {
            format!(
                "{{\"units\":{},\"budget\":{},\"truncated\":{}}}",
                r.units, r.budget, r.truncated
            )
        });
        format!(
            "{{\"frames\":{},\"clock_ms\":{},\"wants_frame\":{},\"display_list_bytes\":{},\"semantic_nodes\":{},\"raster\":{},\"logs\":{}}}",
            p.frames,
            p.host.clock_ms,
            p.host.wants_frame,
            p.host.dl.bytes().len(),
            p.host.sem.len(),
            raster,
            json_strings(&logs)
        )
    })
    .unwrap_or_else(|| "null".into());
    out(json.into_bytes());
}

fn json_strings(items: &[String]) -> String {
    let mut s = String::from("[");
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push('"');
        for c in item.chars() {
            match c {
                '"' => s.push_str("\\\""),
                '\\' => s.push_str("\\\\"),
                c if (c as u32) < 0x20 => s.push_str(&format!("\\u{:04x}", c as u32)),
                c => s.push(c),
            }
        }
        s.push('"');
    }
    s.push(']');
    s
}
