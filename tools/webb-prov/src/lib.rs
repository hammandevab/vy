//! W0, W1 and W2 of docs/webb: the client's rules for the imports, the order
//! it calls a page in, its display list and its drawing, and since W2 its
//! keys (`vy-keys`) and the way it turns the keyboard and the pointer into
//! events, compiled to wasm32 for a web page whose JavaScript runs the
//! page's module (`web/vy-webb.mjs`).
//!
//! Three things are here, one per question of W0 (docs/webb/W0.md):
//!
//! 1. [`instrument`]: the page's module rewritten so that it counts the
//!    fuel the client counts.
//! 2. `vy-render`, unchanged, drawing the display list into RGBA for a
//!    canvas.
//! 3. `vy-runtime` without wasmtime (W1): its check of the page's program,
//!    its rules for the imports through `vy_runtime::imports`, and its
//!    `Runtime`, the order a page is called in (frames, events, focus and
//!    Tab, the budget), loaded through `Runtime::load_with` with
//!    [`JsEngine`], an engine that runs the page in JavaScript. Nothing of
//!    the client is copied here.
//!
//! Since W3 (docs/webb/W3.md) a live page's mouse lock is the browser's
//! to give, under the client's rules ([`webb_host`], [`webb_lock`],
//! [`webb_delta`]), and what it plays is mixed here by the window's own
//! mixer (`vy-audio`) for the browser's Web Audio ([`webb_mix`]). Since
//! W4's stage B (docs/webb/W4.md) a signed page that asks for `net` to the
//! web view's own origin may reach its own rooms there and nothing else
//! ([`webb_site`], [`own_rooms`], [`webb_fetch_next`], [`webb_fetch_done`]),
//! and one that asks for `ime` gets the text a key gives ([`webb_text`]).
//!
//! JavaScript talks to this module through plain exports (`webb_*`) and
//! four imports: `webb.page_call` calls one of the page's six exports,
//! `webb.page_size` gives the size of the page's memory, and
//! `webb.page_in` and `webb.page_out` copy exactly the range a rule reads
//! or writes (granskning 0120, fynd 1). No wasm-bindgen.
#![allow(clippy::missing_safety_doc)]

pub mod instrument;
pub mod package;
#[cfg(target_arch = "wasm32")]
pub mod webgl;

use std::borrow::Cow;
use std::cell::{Cell, RefCell, UnsafeCell};
use vy_abi::event;
use vy_runtime::host::Host;
use vy_runtime::page::{Engine, Export, PageMemory, Start};
use vy_runtime::{
    imports, ClockSource, Error, FetchRequest, IdGrant, IdRequest, Options, RandomSource, Runtime,
    Transport, CALL_HARD_LIMIT_FUEL, FUEL_PER_MS,
};

/// The block JavaScript and this module share: arguments in, result out,
/// fuel left, the page's memory size.
#[repr(C)]
pub struct Io {
    /// Arguments of the import or export being called, as bits; the
    /// result in `[0]`.
    pub args: [u64; 16],
    /// For an import: the fuel left, before and after the call. For an
    /// export ([`page_call`]): the fuel it used.
    pub fuel: u64,
    /// The page's memory in bytes, while an import runs.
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
    // SAFETY: single-threaded; no reference outlives the code that took it.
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
    /// The page's memory in bytes.
    fn page_size() -> u32;
    /// Call the page's export `export` ([`export_code`]) with the
    /// arguments in [`Io::args`] and fuel for the hard limit: 0 and its
    /// result in `args[0]`, 1 when the fuel ran out, 2 when it trapped;
    /// the fuel it used in [`Io::fuel`].
    fn page_call(export: u32) -> u32;
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn page_in(_: u32, _: u32, _: *mut u8) {}
#[cfg(not(target_arch = "wasm32"))]
unsafe fn page_out(_: *const u8, _: u32, _: u32) {}
#[cfg(not(target_arch = "wasm32"))]
unsafe fn page_size() -> u32 {
    0
}
#[cfg(not(target_arch = "wasm32"))]
unsafe fn page_call(_: u32) -> u32 {
    2
}

// ---------------------------------------------------------------------------
// The engine.

/// The page's memory, in the other program: every read is a copy of
/// exactly the range a rule asks for, every write a copy back.
pub struct JsMemory {
    size: u32,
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
        unsafe { page_in(ptr, len, bytes.as_mut_ptr()) };
        Some(Cow::Owned(bytes))
    }

    fn write(&mut self, ptr: u32, len: u32, fill: &mut dyn FnMut(&mut [u8])) -> bool {
        if !self.inside(ptr, len) {
            return false;
        }
        let mut bytes = vec![0; len as usize];
        fill(&mut bytes);
        // SAFETY: `bytes` holds `len` bytes.
        unsafe { page_out(bytes.as_ptr(), ptr, len) };
        true
    }
}

/// The engine of a web page: the page's module runs in the browser's
/// WebAssembly and counts its own fuel ([`instrument`]); its imports come
/// back here through [`webb_call`].
pub struct JsEngine {
    host: Host,
}

thread_local! {
    /// The host state of the engine whose export call is running, for the
    /// imports the page makes meanwhile ([`webb_call`]).
    static CURRENT: Cell<*mut Host> = const { Cell::new(std::ptr::null_mut()) };
}

/// The number JavaScript knows each export by, and its arguments as bits.
fn export_code(export: Export) -> (u32, [u64; 5]) {
    let i = |v: i32| u64::from(v as u32);
    let f = |v: f32| u64::from(v.to_bits());
    match export {
        Export::Init {
            abi_minor,
            width,
            height,
            scale,
        } => (0, [i(abi_minor), i(width), i(height), f(scale), 0]),
        Export::Frame { dt_ms } => (1, [i(dt_ms), 0, 0, 0, 0]),
        Export::Event { kind, a, b, c, d } => (2, [i(kind), i(a), i(b), i(c), i(d)]),
        Export::Resize {
            width,
            height,
            scale,
        } => (3, [i(width), i(height), f(scale), 0, 0]),
        Export::Suspend => (4, [0; 5]),
        Export::Alloc { len } => (5, [i(len), 0, 0, 0, 0]),
    }
}

impl Engine for JsEngine {
    type Memory<'a> = JsMemory;

    fn host(&self) -> &Host {
        &self.host
    }

    fn host_mut(&mut self) -> &mut Host {
        &mut self.host
    }

    fn call(&mut self, export: Export) -> Result<(i32, u64), (Error, u64)> {
        let (code, args) = export_code(export);
        io().args[..5].copy_from_slice(&args);
        // The page's imports reach the host through CURRENT while the page
        // runs; this frame does not touch `self` until it returns.
        let host: *mut Host = &mut self.host;
        let before = CURRENT.with(|c| c.replace(host));
        // SAFETY: an import of `webb`; JavaScript calls the page and returns.
        let status = unsafe { page_call(code) };
        CURRENT.with(|c| c.set(before));
        let io = io();
        let used = io.fuel;
        match status {
            0 => Ok((io.args[0] as u32 as i32, used)),
            // Stopped at the hard limit: the client's engine counts the
            // call as using the whole limit, whatever the last instruction
            // added past it (its fuel left is 0), and so does this one.
            1 => Err((
                Error::OverBudget {
                    used_ms: CALL_HARD_LIMIT_FUEL.div_ceil(FUEL_PER_MS) as u32,
                },
                CALL_HARD_LIMIT_FUEL,
            )),
            _ => Err((Error::Trap("the page trapped".into()), used)),
        }
    }

    fn memory(&mut self) -> JsMemory {
        // SAFETY: an import of `webb`.
        JsMemory {
            size: unsafe { page_size() },
        }
    }
}

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
    /// Set by [`webb_live`] for the next page loaded: the key of its
    /// `random` (SPEC-5.2.11).
    static LIVE: Cell<Option<[u8; 32]>> = const { Cell::new(None) };
    /// Set by [`webb_site`] for the next package loaded: the web view's
    /// own origin and the page's name in its address.
    static SITE: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
    /// The page being put together from its parts ([`webb_manifest`]).
    static PARTS: RefCell<Option<package::Parts>> = const { RefCell::new(None) };
    /// Set by [`webb_id_offer`] for the next package loaded: what the main
    /// thread can give of `identity` (W4, step C, SPEC-7.2.7).
    static ID_OFFER: Cell<IdGrant> = const { Cell::new(IdGrant::Off) };
    /// What the browser keeps for the web view's origin, for the next
    /// package loaded ([`webb_kept`]); `None` when it keeps nothing here.
    static KEPT: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

/// The most of a page's `storage` the web view grants without asking: what
/// the client's standard policy grants (SPEC-8.2.3).
const STORAGE_KB: u32 = 1024;

/// The runtime of the page, and what the canvas was last given.
struct Page {
    rt: Runtime<JsEngine>,
    image: Option<vy_render::RgbaImage>,
    raster: Option<vy_render::RasterReport>,
    /// What [`webb_load_package`] found: JSON for [`webb_package_info`].
    package: Option<String>,
    /// Shown in a browser (W2, [`webb_live`]): the browser's clock, and
    /// the lock and sound taken as the web view takes them ([`settle`]).
    live: bool,
    /// What came while a live page rested after its forced `vy_suspend`,
    /// for [`webb_wake`] to give it in order.
    resting: Vec<Held>,
    /// The window's rasterizer for a live page ([`webb_present`]): the
    /// reference's bytes, drawing only what changed, on this one thread.
    renderer: Option<vy_render::Renderer>,
    /// Keys whose press was the browser's ([`browsers_key`]): their
    /// release is not the page's either.
    kept: Vec<i32>,
    /// The manifest says `taps` ([`webb_tap`]).
    taps: bool,
    /// The page's module imports `dl_scene`: it draws with the 3D layer,
    /// which the web view draws with WebGL 2 (W3, [`webb_scene`]).
    scene: bool,
    /// And `dl_look`: in linear light (SPEC-H.3.3), where its images lie as
    /// such on the card. Those given before the card was there ([`webb_decoded`]).
    linear: bool,
    given: Vec<u16>,
    /// The window's GPU path on the canvas's WebGL 2 (W3,
    /// `webb_gpu_start`).
    #[cfg(target_arch = "wasm32")]
    gpu: Option<vy_render::gl::GlRaster>,
    /// The window's mixer, for this one page (W3, step 3): what it plays,
    /// tried again and mixed as the window mixes it (SPEC-F.2.9,
    /// SPEC-11.3.6), for the browser to play ([`webb_mix`]).
    mixer: vy_audio::Mixer,
    /// What the page asked of the mouse lock that the glue has not taken
    /// ([`webb_host`]): [`HOST_LOCK`] or [`HOST_LET_GO`].
    asks: i32,
    /// The Ctrl keys (USB HID 224 and 228) held down, as the page was
    /// given them.
    ctrl: [bool; 2],
    /// A Ctrl key was held when the lock was let go: keys with Ctrl are
    /// the page's until it is up (SPEC-11.3.7).
    ctrl_from_lock: bool,
    /// What the page may reach with `net` (W4, stage B, SPEC-7.2.6): the
    /// URL of its own rooms, `<origin>/_vy/room/<page>/`, when `net` was
    /// granted; nothing otherwise.
    rooms: Option<String>,
    /// `ime` was granted: the text a key gives reaches the page.
    ime: bool,
    /// What else the page may reach while it may ask for `identity` (W4,
    /// step C, SPEC-7.2.7): the ID service's nonce,
    /// `<origin>/_vy/id/nonce`, and its own keeping,
    /// `<origin>/_vy/keep/<page>/`; nothing when `identity` was not
    /// offered.
    id_paths: Option<(String, String)>,
    /// What it still waits for of its package (SPEC-M.4.1).
    late: Option<package::Late>,
    /// Requests of its rooms the page made, for the main thread to make
    /// with the browser's `fetch` ([`webb_fetch_next`]).
    fetches: Vec<FetchRequest>,
    /// Requests for an assertion the page got ids for, for the main
    /// thread to ask the user and sign with the web key ([`webb_id_next`]).
    ids: Vec<IdRequest>,
}

impl Page {
    /// The bytes the site gave for a part that was still on its way
    /// (SPEC-M.4.4): from now on it is here, for the page and the mixer.
    fn arrived(&mut self, hash: &vy_manifest::Hash, bytes: &[u8]) -> Result<(), String> {
        let Some(late) = &mut self.late else {
            return Ok(());
        };
        for id in late.take(hash, bytes)? {
            let r = &late.manifest.resources[usize::from(id) - 1];
            self.mixer.add_file(TAB, u32::from(id), bytes);
            let resource = vy_render::Resource {
                bytes: bytes.to_vec(),
                pixels: vy_render::Resource::declared(&r.mime, r.w, r.h),
            };
            self.rt.arrived(id, resource);
        }
        Ok(())
    }

    /// The hashes of what the page has asked about and still waits for,
    /// since this was last asked: for a page with `net` to its own origin,
    /// where they may be fetched first; none for any other, for they would
    /// tell the site what the page does (SPEC-M.4.3).
    fn asked_for(&mut self) -> Vec<String> {
        let asked = self.rt.take_asked();
        let (Some(late), Some(_)) = (&self.late, &self.rooms) else {
            return Vec::new();
        };
        let hash = |id: &u16| late.manifest.resources[usize::from(*id) - 1].hash.hex();
        asked.iter().map(hash).collect()
    }
}

/// What came for a page while it rested (SPEC-11.3.10).
enum Held {
    Event([i32; 5]),
    Tap(bool, i32, i32),
    Text(String),
    Fetched(i32, i32, Vec<u8>),
    Signed(i32, i32, Vec<u8>),
    Identity(IdGrant),
}

/// The mixer's number for the one page a core shows.
const TAB: vy_audio::Tab = 1;

/// Bits of [`webb_host`]: the page asks for the mouse lock, it let go of
/// it (or the runtime took it back: Escape, a hidden tab), and something
/// it plays sounds, heard or silenced.
const HOST_LOCK: i32 = 1;
const HOST_LET_GO: i32 = 2;
const HOST_SOUNDING: i32 = 4;
const HOST_FETCH: i32 = 8;
/// Its sound list goes on, heard or not (SPEC-M.3.7).
const HOST_GOING: i32 = 32;
/// A bit of [`webb_host`]: requests for an assertion wait for the main
/// thread ([`webb_id_next`]).
const HOST_ID: i32 = 16;

/// The most events kept for a resting page; the rest of a long rest is
/// dropped, as a key held down repeats far fewer times than this in
/// 250 ms.
const MAX_RESTING_EVENTS: usize = 256;

fn with_page<R>(f: impl FnOnce(&mut Page) -> R) -> Option<R> {
    PAGE.with(|p| p.borrow_mut().as_mut().map(f))
}

/// Why a call failed, in `out`: -2 for a call stopped at the hard limit,
/// -1 for anything else.
fn failed(e: Error) -> i32 {
    let over = matches!(e, Error::OverBudget { .. });
    out(e.to_string().into_bytes());
    if over {
        -2
    } else {
        -1
    }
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

/// Load a page's module as the headless client does, through
/// `Runtime::load_with`: its hash, the ABI, `memory_max` (SPEC-8.1.3) and
/// then the rewrite ([`instrument::for_web`]: fuel counted, NaNs made
/// canonical, `f32` arguments as bits), with no capabilities, the headless
/// clock and random source. There is no way to load a page without the
/// whole rewrite (granskning 0125, fynd 3). 0 and the module to run in
/// `out`, or -1 and why in `out`.
#[no_mangle]
pub unsafe extern "C" fn webb_load(ptr: *const u8, len: u32, memory_max: u32) -> i32 {
    let wasm = std::slice::from_raw_parts(ptr, len as usize);
    let options = Options {
        memory_max_pages: memory_max,
        ..Options::default()
    };
    load(wasm, &vy_runtime::sha256(wasm), options, None)
}

/// Load a signed package as the client loads one (W1, "läsa hela
/// paketet"): read by [`package::open`], the client's `Package::unpack`
/// and its signature judged against the site's `/.well-known/vy-key`, its
/// bytes as served (`key_len` `u32::MAX`: the glue could not fetch it);
/// the glue stops reading each at the client's cap plus one byte, and the
/// core refuses what is over it (granskning 0128, fynd 1). Then the module
/// loaded as [`webb_load`] loads one, with what the manifest says: its
/// hash, its ABI, its `memory_max` and its resources with their image
/// sizes, as the client's window hands them to a tab. Without
/// [`webb_site`] before it no capability is granted, and
/// [`webb_package_info`] says why the page is not trusted. After it the
/// page runs in the web view's mode (SPEC-7.2.3): `ime` if it asks for it,
/// `net` only to its own rooms and only as [`own_rooms`] says, `storage`
/// where the browser keeps it ([`webb_kept`]), and nothing else. 0 and the module to run in `out`, or -1 and why in `out`, with
/// the client's text for a refused package.
#[no_mangle]
pub unsafe extern "C" fn webb_load_package(
    ptr: *const u8,
    len: u32,
    key_ptr: *const u8,
    key_len: u32,
) -> i32 {
    let bytes = std::slice::from_raw_parts(ptr, len as usize);
    load_opened(package::open(bytes, key_file(key_ptr, key_len)))
}

/// The key file as the glue gave it: `u32::MAX` long, it could not fetch it.
unsafe fn key_file<'a>(ptr: *const u8, len: u32) -> Result<&'a [u8], String> {
    if len == u32::MAX {
        return Err("the glue could not fetch it".to_string());
    }
    Ok(std::slice::from_raw_parts(ptr, len as usize))
}

/// A page to load from its bare manifest (SPEC-7.2.1): its bytes as the
/// site served them. 0 and the parts to fetch in `out`, as JSON: a list of
/// `{"hash", "size", "later"}`, each to be asked for at `/_vy/<hash>` and
/// given with [`webb_part`]; or -1 and why in `out`. Then
/// [`webb_load_parts`], when all but those that say `later` are given: they
/// may come while the page runs (SPEC-7.3.3).
#[no_mangle]
pub unsafe extern "C" fn webb_manifest(ptr: *const u8, len: u32) -> i32 {
    match package::Parts::open(std::slice::from_raw_parts(ptr, len as usize)) {
        Ok(parts) => {
            let list: Vec<String> = parts
                .missing()
                .iter()
                .map(|p| {
                    let (hash, size, later) = (p.hash.hex(), p.size, p.later);
                    format!("{{\"hash\":\"{hash}\",\"size\":{size},\"later\":{later}}}")
                })
                .collect();
            out(format!("[{}]", list.join(",")).into_bytes());
            PARTS.with(|p| *p.borrow_mut() = Some(parts));
            0
        }
        Err(why) => {
            out(why.into_bytes());
            -1
        }
    }
}

/// The bytes the site gave for the part whose SHA-256 is the 32 bytes at
/// `hash`. 0, or -1 and why in `out` when they are not that part: the glue
/// may ask for it again.
#[no_mangle]
pub unsafe extern "C" fn webb_part(hash: *const u8, ptr: *const u8, len: u32) -> i32 {
    let mut of = [0; 32];
    of.copy_from_slice(std::slice::from_raw_parts(hash, 32));
    let of = vy_manifest::Hash(of);
    let bytes = std::slice::from_raw_parts(ptr, len as usize);
    let given = PARTS.with(|p| match p.borrow_mut().as_mut() {
        Some(parts) => parts.give(&of, bytes.to_vec()),
        None => with_page(|page| page.arrived(&of, bytes))
            .unwrap_or_else(|| Err("no manifest is open".to_string())),
    });
    match given {
        Ok(()) => 0,
        Err(why) => {
            out(why.into_bytes());
            -1
        }
    }
}

/// Load the page of [`webb_manifest`] whose parts are given, as
/// [`webb_load_package`] loads one from its package.
#[no_mangle]
pub unsafe extern "C" fn webb_load_parts(key_ptr: *const u8, key_len: u32) -> i32 {
    let opened = match PARTS.with(|p| p.borrow_mut().take()) {
        Some(parts) => parts.finish(key_file(key_ptr, key_len)),
        None => Err("no manifest is open".to_string()),
    };
    load_opened(opened)
}

/// Load a page that has been read, or say why it could not be.
fn load_opened(opened: Result<package::Opened, String>) -> i32 {
    // Taken first, so that they are for this package and no later one.
    let site = SITE.with(|s| s.borrow_mut().take());
    let offer = ID_OFFER.with(|o| o.replace(IdGrant::Off));
    let kept = KEPT.with(|k| k.borrow_mut().take());
    let opened = match opened {
        Ok(opened) => opened,
        Err(why) => {
            out(why.into_bytes());
            return -1;
        }
    };
    let identity_of_page = opened.package.identity();
    let coming = opened.coming;
    let vy_manifest::Package {
        manifest,
        module,
        resources,
    } = opened.package;
    let options = Options {
        abi_minor: manifest.abi.minor,
        memory_max_pages: manifest.memory_max,
        // Taken as they are and not copied: they can be the whole of
        // 192 MB (SPEC-4.1.5), and this memory never gives any back.
        resources: resources
            .into_iter()
            .zip(&manifest.resources)
            .map(|(bytes, r)| vy_render::Resource {
                bytes,
                pixels: vy_render::Resource::declared(&r.mime, r.w, r.h),
            })
            .collect(),
        coming: coming.clone(),
        ..Options::default()
    };
    // The web view's mode (W4, stage B, SPEC-7.2.3, SPEC-7.2.6): `ime` as
    // the client's standard policy grants it, `net` only to the page's own
    // rooms, and nothing else. An origin or a name that gives no rooms
    // grants no `net` and refuses nothing (granskning 0145, fynd 1).
    let restriction = &opened.restriction;
    let mut options = options;
    let mut rooms = None;
    let mut ime = false;
    let mut id_paths = None;
    // What the info says of `identity`: "none" when the page could not
    // have it here, "off" when it could and the main thread offers none
    // (the browser is not paired), "ask" or "on" as offered.
    let mut identity = "none";
    let mut storage = false;
    if let Some((origin, page)) = site {
        let caps = &manifest.capabilities;
        let asked = caps.net.as_ref().map_or(&[][..], |net| &net.origins[..]);
        rooms = own_rooms(&origin, &page, asked, restriction);
        if rooms.is_some() {
            // `identity` only with the page's own rooms: its own origin,
            // its own name, a signature that holds (SPEC-7.2.7). Whether
            // the site is its own ID service and the browser is paired is
            // the main thread's offer.
            if caps.identity.is_some() {
                identity = match offer {
                    IdGrant::Off => "off",
                    IdGrant::Ask => "ask",
                    IdGrant::On => "on",
                };
                if offer != IdGrant::Off {
                    options.identity = offer;
                    id_paths = Some((
                        format!("{origin}/_vy/id/nonce"),
                        format!("{origin}/_vy/keep/{page}/"),
                    ));
                }
            }
            options.capabilities.net = true;
            options.net_origins = vec![origin];
            options.transport = Transport::External;
        }
        if caps.ime.is_some() {
            options.capabilities.ime = true;
            ime = true;
        }
        // `storage` where the browser keeps it, for a page whose signature
        // holds, as much as the client grants without asking
        // (SPEC-7.2.8). What does not parse is no storage, as in the
        // client.
        let signed = matches!(restriction, package::Restriction::NotConfirmed { .. });
        if let (Some(asked), Some(kept), true) = (&caps.storage, kept, signed) {
            options.capabilities.storage = true;
            options.storage_quota_bytes = u64::from(asked.quota_kb.min(STORAGE_KB)) << 10;
            options.storage = vy_runtime::kept::decode(&kept)
                .unwrap_or_default()
                .into_iter()
                .collect();
            storage = true;
        }
    }
    let key_id = manifest
        .sig
        .as_ref()
        .map(|s| s.key_id.as_str())
        .unwrap_or("");
    // `key_id` is any text and not signed: escaped like the name
    // (granskning 0128, fynd 2).
    let info = format!(
        "{{\"name\":{},\"identity\":\"{}\",\"key_id\":{},\"restriction\":\"{}\",\"reason\":{},\"resources\":{},\"net\":{},\"ime\":{},\"storage\":{},\"id\":\"{}\",\"abi\":{},\"touch\":{}}}",
        json_string(&manifest.name),
        identity_of_page.hex(),
        json_string(key_id),
        restriction.code(),
        json_string(restriction.reason()),
        manifest.resources.len(),
        rooms.is_some(),
        ime,
        storage,
        identity,
        manifest.abi.minor,
        json_touch(manifest.touch.as_ref()),
    );
    let loaded = load(&module, &manifest.module.hash.0, options, Some(info));
    if loaded == 0 {
        let taps = manifest.touch.as_ref().is_some_and(|t| t.taps);
        with_page(|p| p.taps = taps);
        with_page(|p| {
            p.rooms = rooms;
            p.ime = ime;
            p.id_paths = id_paths;
            if !coming.is_empty() {
                p.late = Some(package::Late { manifest, coming });
            }
        });
    }
    loaded
}

/// The web view's own origin (`location.origin`: the scheme, host and port
/// it was loaded from) and the page's name in its address (`/webb/<page>`,
/// as the address has it), for the next package loaded (W4, stage B,
/// SPEC-7.2.6): the page runs in the web view's mode, and
/// [`webb_load_package`] grants what [`own_rooms`] says. Whatever the two
/// are, nothing is refused: an origin or a name that gives no rooms only
/// means that the page runs without `net` (granskning 0145, fynd 1).
#[no_mangle]
pub unsafe extern "C" fn webb_site(
    origin_ptr: *const u8,
    origin_len: u32,
    page_ptr: *const u8,
    page_len: u32,
) {
    let text = |ptr: *const u8, len: u32| {
        std::str::from_utf8(std::slice::from_raw_parts(ptr, len as usize))
            .unwrap_or("")
            .to_string()
    };
    let site = (text(origin_ptr, origin_len), text(page_ptr, page_len));
    SITE.with(|s| *s.borrow_mut() = Some(site));
}

/// What the browser keeps for the web view's origin (SPEC-7.2.8, SPEC-9.5.1),
/// in the form of `vy_runtime::kept`, for the next package loaded: a page
/// that asks for `storage` starts with it. Not called where the browser
/// keeps nothing (a private window, say): then no page gets `storage`.
#[no_mangle]
pub unsafe extern "C" fn webb_kept(ptr: *const u8, len: u32) {
    let bytes = std::slice::from_raw_parts(ptr, len as usize).to_vec();
    KEPT.with(|k| *k.borrow_mut() = Some(bytes));
}

/// How many times the page has changed its storage: the glue keeps it anew
/// when this has moved (SPEC-9.5.4).
#[no_mangle]
pub extern "C" fn webb_storage_revision() -> f64 {
    with_page(|p| p.rt.storage_revision() as f64).unwrap_or(0.0)
}

/// The page's storage, in `out`, in the form [`webb_kept`] takes.
#[no_mangle]
pub extern "C" fn webb_storage() {
    let bytes = with_page(|p| vy_runtime::kept::encode(p.rt.storage()));
    out(bytes.unwrap_or_default());
}

/// The page's own rooms, `<origin>/_vy/room/<page>/`, when the web view
/// grants it `net` (SPEC-7.2.6), and `None` when it runs without: `origin`
/// is one that `vy_runtime::origin_of` takes as it is (`https://`, or
/// `http://` to loopback; no path), `page` is one segment of a path of
/// letters `A`-`Z` and `a`-`z`, digits and `-`, `_` and `.` (no directory,
/// nothing percent-encoded), every origin in `asked`, the page's `net`, is
/// `origin`, and the signature holds under a key in the site's key file
/// ([`package::Restriction::NotConfirmed`]; granskning 0145, fynd 4).
fn own_rooms(
    origin: &str,
    page: &str,
    asked: &[String],
    restriction: &package::Restriction,
) -> Option<String> {
    let origin_ok = vy_runtime::origin_of(origin).as_deref() == Some(origin);
    let page_ok = !page.is_empty()
        && page.len() <= 255
        && page != "."
        && page != ".."
        && page
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    let own = !asked.is_empty()
        && asked
            .iter()
            .all(|o| vy_runtime::origin_of(o).as_deref() == Some(origin));
    let signed = matches!(restriction, package::Restriction::NotConfirmed { .. });
    (origin_ok && page_ok && own && signed).then(|| format!("{origin}/_vy/room/{page}/"))
}

/// True when `url` is a request of the page's own rooms, `rooms` and one
/// segment of at most 16 lower-case letters after it (`join`, `sync` …):
/// nothing else on the site, and nothing that a browser would read as
/// another path (`..`, `%2e`, a query).
fn room_path(url: &str, rooms: &str) -> bool {
    url.strip_prefix(rooms).is_some_and(|rest| {
        !rest.is_empty() && rest.len() <= 16 && rest.bytes().all(|b| b.is_ascii_lowercase())
    })
}

/// What [`webb_load_package`] found, as JSON in `out`: the page's name,
/// identity and signing key, and why it is in restricted mode (`code`
/// and the client's Swedish reason), and the minor ABI it is made for;
/// `null` for a page loaded as a bare
/// module.
#[no_mangle]
pub extern "C" fn webb_package_info() {
    let json = with_page(|p| p.package.clone()).flatten();
    out(json.unwrap_or_else(|| "null".into()).into_bytes());
}

/// The images the page has not drawn, as JSON in `out`: of each its id, and
/// where its bytes lie. For another core to decode ([`webb_decode`]) while
/// this one runs the page.
#[no_mangle]
pub extern "C" fn webb_undrawn() {
    let all = with_page(|p| {
        let one = |(id, b): (u16, &[u8])| format!("[{id},{},{}]", b.as_ptr() as u32, b.len());
        p.rt.images()
            .undrawn()
            .map(one)
            .collect::<Vec<_>>()
            .join(",")
    });
    out(format!("[{}]", all.unwrap_or_default()).into_bytes());
}

/// The pixels of an image, in a core that runs no page: its width and height
/// then RGBA, and then
/// its smaller sizes for the 3D layer, in `out`. -1 when it is none.
#[no_mangle]
pub unsafe extern "C" fn webb_decode(ptr: *const u8, len: u32) -> i32 {
    let raw = std::slice::from_raw_parts(ptr, len as usize).to_vec();
    let mut alone = vy_render::ImageCache::from_bytes(vec![raw]);
    alone.ensure(1);
    let Ok(img) = alone.get(1) else {
        return -1;
    };
    let smaller = alone.smaller(1);
    let mut bytes = Vec::with_capacity(8 + img.data.len() + smaller.len());
    bytes.extend(img.width.to_le_bytes());
    bytes.extend(img.height.to_le_bytes());
    bytes.extend(&img.data);
    bytes.extend(smaller);
    out(bytes);
    0
}

/// What the page's first picture needs on the card that is there to be made,
/// while it does something else: a second's work, that it would stand still for.
fn ahead(p: &mut Page) {
    #[cfg(target_arch = "wasm32")]
    if let Some(raster) = &mut p.gpu {
        raster.ahead(&webgl::WebGl, p.rt.images(), &p.given);
        p.given.clear();
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = p;
}

/// What [`webb_decode`] of another core made of image `id`.
#[no_mangle]
pub unsafe extern "C" fn webb_decoded(id: u32, ptr: *const u8, len: u32) {
    let bytes = std::slice::from_raw_parts(ptr, len as usize);
    let (Ok(id), Some((size, data))) = (u16::try_from(id), bytes.split_at_checked(8)) else {
        return;
    };
    let side = |k: usize| u32::from_le_bytes([size[k], size[k + 1], size[k + 2], size[k + 3]]);
    let (width, height) = (side(0), side(4));
    let own = u64::from(width) * u64::from(height) * 4;
    let Some((data, smaller)) = usize::try_from(own)
        .ok()
        .and_then(|n| data.split_at_checked(n))
    else {
        return;
    };
    let img = vy_render::RgbaImage {
        width,
        height,
        data: data.to_vec(),
    };
    with_page(|p| {
        p.rt.images().give(id, img, smaller);
        if p.linear && !smaller.is_empty() {
            p.given.push(id);
            ahead(p);
        }
    });
}

/// Load `wasm`, whose hash `sha256` is, as the headless client does,
/// through `Runtime::load_with`, and rewrite it for the web.
fn load(wasm: &[u8], sha256: &[u8; 32], mut options: Options, package: Option<String>) -> i32 {
    let key = LIVE.with(|l| l.take());
    let live = key.is_some();
    if let Some(key) = key {
        options.clock = ClockSource::External;
        // The client's own generator, keyed by the browser's CSPRNG: a
        // page shown in a tab is no headless run (SPEC-5.2.11).
        options.random = RandomSource::ChaCha20(key);
    }
    let scene = imports(wasm, "dl_scene");
    let linear = imports(wasm, "dl_look");
    // The files the page may open as sounds (SPEC-M.2.1).
    let mut mixer = vy_audio::Mixer::new();
    let files = options.resources.iter().map(|r| &r.bytes[..]);
    mixer.set_files(TAB, vy_audio::files((1..).zip(files)));
    let mut rewritten = Vec::new();
    let loaded = Runtime::load_with(wasm, sha256, options, |start: Start<'_>| {
        let page = instrument::for_web(start.wasm, start.memory_max_pages, true)
            .map_err(Error::Invalid)?;
        rewritten = page.wasm;
        Ok(JsEngine { host: start.host })
    });
    match loaded {
        Ok(rt) => {
            PAGE.with(|p| {
                *p.borrow_mut() = Some(Page {
                    rt,
                    image: None,
                    raster: None,
                    package,
                    live,
                    resting: Vec::new(),
                    renderer: None,
                    kept: Vec::new(),
                    taps: false,
                    scene,
                    linear,
                    given: Vec::new(),
                    #[cfg(target_arch = "wasm32")]
                    gpu: None,
                    mixer,
                    asks: 0,
                    ctrl: [false; 2],
                    ctrl_from_lock: false,
                    rooms: None,
                    ime: false,
                    id_paths: None,
                    late: None,
                    fetches: Vec::new(),
                    ids: Vec::new(),
                })
            });
            out(rewritten);
            0
        }
        Err(e) => {
            out(e.to_string().into_bytes());
            -1
        }
    }
}

/// The most fuel one call of a page's export may use, the client's
/// `CALL_HARD_LIMIT_FUEL`: the glue sets the page's `vy_fuel_limit` from
/// it, and keeps no number of its own.
#[no_mangle]
pub extern "C" fn webb_hard_limit() -> i64 {
    CALL_HARD_LIMIT_FUEL as i64
}

/// The rule for `vy.<name>`: its index, with its signature in `out`
/// (`params>result`, one letter each: `i` for `i32`, `I` for `i64`, `f`
/// for `f32`); -1 for a name the rules do not define.
#[no_mangle]
pub unsafe extern "C" fn webb_import(ptr: *const u8, len: u32) -> i32 {
    let name = std::str::from_utf8(std::slice::from_raw_parts(ptr, len as usize)).unwrap_or("");
    let (Some((index, _)), Some(sig)) = (imports::import(name), vy_abi::import(name)) else {
        return -1;
    };
    let letter = |t: &vy_abi::Ty| match t {
        vy_abi::Ty::I32 => 'i',
        vy_abi::Ty::I64 => 'I',
        vy_abi::Ty::F32 => 'f',
    };
    let mut s: String = sig.params.iter().map(letter).collect();
    s.push('>');
    s.extend(sig.result.iter().map(letter));
    out(s.into_bytes());
    index as i32
}

/// Run rule `index` with the arguments and fuel in [`Io`], as the client's
/// engine does: the rule, then the fuel it owes for host work taken from
/// what is left. 0 and the result in `args[0]`, 1 when the fuel ran out
/// (the page must stop), 2 for another error (in `out`).
#[no_mangle]
pub extern "C" fn webb_call(index: u32) -> i32 {
    let Some(rule) = imports::imports().get(index as usize) else {
        out(b"no such rule".to_vec());
        return 2;
    };
    let current = CURRENT.with(Cell::get);
    let run = |host: &mut Host| {
        let io = io();
        let args = io.args;
        let mut mem = JsMemory { size: io.page_len };
        let result = (rule.call)(host, &mut mem, &args);
        let owed = host.take_pending_fuel();
        let left = io.fuel;
        if owed > 0 && owed >= left {
            io.fuel = 0;
            return 1;
        }
        io.fuel = left - owed;
        io.args[0] = result;
        0
    };
    if current.is_null() {
        // Outside an export call (a test calling a rule on its own).
        with_page(|p| run(&mut p.rt.engine_mut().host)).unwrap_or(2)
    } else {
        // SAFETY: set by `JsEngine::call` for the call that is running; the
        // runtime does not touch the host until the page returns.
        run(unsafe { &mut *current })
    }
}

/// `vy_init` (SPEC-5.1.1) through the client's call order: 0, or -1 or -2
/// ([`failed`]).
#[no_mangle]
pub extern "C" fn webb_init(width: u32, height: u32, scale: f32) -> i32 {
    with_page(|p| match p.rt.init(width, height, scale) {
        Ok(()) => 0,
        Err(e) => failed(e),
    })
    .unwrap_or(-1)
}

/// `vy_frame` through the client's call order (SPEC-5.1.2): `dt_ms` from
/// the headless clock, or for a live page from the browser's
/// ([`webb_set_clock`]), the budget and its events, focus after the
/// frame. 0, or -1 or -2 ([`failed`]).
#[no_mangle]
pub extern "C" fn webb_frame() -> i32 {
    with_page(|p| {
        let ran = p.rt.frame().map(|_| ()).and_then(|()| settle(p));
        match ran {
            Ok(_) => 0,
            Err(e) => failed(e),
        }
    })
    .unwrap_or(-1)
}

/// `vy_event` through the client's call order (SPEC-5.1.3): Tab and a
/// press move the host's focus first (SPEC-10.3.1), a key held is kept
/// (SPEC-5.2.6). 1 when the page wants a frame, 0 when not, or -1 or -2
/// ([`failed`]).
#[no_mangle]
pub extern "C" fn webb_event(kind: i32, a: i32, b: i32, c: i32, d: i32) -> i32 {
    with_page(|p| {
        if p.live && p.rt.is_suspended() {
            if p.resting.len() < MAX_RESTING_EVENTS {
                p.resting.push(Held::Event([kind, a, b, c, d]));
            }
            return 0;
        }
        let locked = p.rt.locked();
        let delivered = p.rt.event(kind, a, b, c, d);
        lock_moved(p, locked);
        match delivered.and_then(|redraw| Ok(settle(p)? || redraw)) {
            Ok(redraw) => i32::from(redraw),
            Err(e) => failed(e),
        }
    })
    .unwrap_or(-1)
}

/// A finger's tap beside the drawn gamepad's buttons, at `x`, `y` in
/// logical pixels (SPEC-7.2.10): `down` 1, and 0 when it is let go. A
/// click for the page, in its middle as a locked mouse's (SPEC-E.2.3), or
/// where the finger was when its manifest says `taps` (SPEC-8.1.2). As
/// [`webb_event`].
#[no_mangle]
pub extern "C" fn webb_tap(down: i32, x: f32, y: f32) -> i32 {
    tap(down != 0, x100(x), x100(y))
}

fn tap(down: bool, x: i32, y: i32) -> i32 {
    with_page(|p| {
        if p.live && p.rt.is_suspended() {
            if p.resting.len() < MAX_RESTING_EVENTS {
                p.resting.push(Held::Tap(down, x, y));
            }
            return 0;
        }
        let delivered = p.rt.tapped(down, x, y, p.taps);
        match delivered.and_then(|redraw| Ok(settle(p)? || redraw)) {
            Ok(redraw) => i32::from(redraw),
            Err(e) => failed(e),
        }
    })
    .unwrap_or(-1)
}

/// The user touched the gamepad the web view draws on a touch screen
/// (SPEC-7.2.10): the page is told of it from now on, by [`webb_event`]
/// with `PAD`, though no button was pressed (SPEC-L.33.3).
#[no_mangle]
pub extern "C" fn webb_pad_drawn() {
    with_page(|p| p.rt.pad_drawn());
}

/// After a call that may have locked the mouse or let it go: a lock
/// given forgets a Ctrl held from the last one, and a lock let go while a
/// Ctrl key is held leaves keys with Ctrl the page's until it is up
/// (SPEC-11.3.7), as the window does.
fn lock_moved(p: &mut Page, was: bool) {
    let now = p.rt.locked();
    if now && !was {
        p.ctrl_from_lock = false;
    } else if was && !now {
        p.ctrl_from_lock = p.ctrl.iter().any(|&held| held);
    }
}

/// What a live page asked of the host since the last call, taken as the
/// web view takes it (W3, steps 2 and 3, SPEC-7.2.4, SPEC-7.2.5). Its
/// sounds go to the window's mixer, which tries each again as the
/// window's process does (SPEC-F.2.9: a sound the runtime would not have
/// passed on is not kept, a play of a page that is not heard plays
/// nothing). What it asked of the mouse lock is left for the glue
/// ([`webb_host`]): the browser gives the lock, after the checks of
/// SPEC-E.2.7 on the main thread, and its answer comes back through
/// [`webb_lock`]. A release by the page the runtime has answered already
/// (SPEC-E.2.2). Nothing here answers the page, so it never wants a frame
/// for it. A headless page is left as it was: the tests drive it as
/// `vy-cli` does.
fn settle(p: &mut Page) -> Result<bool, Error> {
    if !p.live {
        return Ok(false);
    }
    // The page's requests (W4, stage B, SPEC-7.2.6): those of its own
    // rooms go to the main thread; any other is made by nobody, and the
    // page is told so as FETCH_DONE with E_DENIED. The runtime has held
    // them to the manifest's origin, the caps and the rate (SPEC-5.2.7,
    // SPEC-5.2.8, SPEC-9.3.1) before they came here.
    let mut redraw = false;
    let id_on = p.rt.id_grant() != IdGrant::Off;
    for f in p.rt.take_fetch_requests() {
        let rooms = p
            .rooms
            .as_deref()
            .is_some_and(|rooms| room_path(&f.url, rooms));
        // With `identity` (W4, step C, SPEC-7.2.7): the ID service's
        // nonce, and the page's own keeping; nothing else of the service.
        let id = id_on
            && p.id_paths
                .as_ref()
                .is_some_and(|(nonce, keep)| f.url == *nonce || room_path(&f.url, keep));
        if rooms || id {
            p.fetches.push(f);
        } else {
            let denied =
                p.rt.fetch_complete(f.id, vy_abi::err::E_DENIED, Vec::new())?;
            redraw |= denied.unwrap_or(false);
        }
    }
    // Its requests for an assertion (SPEC-G.2.2): the main thread asks
    // the user and signs with the web key (W4, step C).
    p.ids.extend(p.rt.take_id_requests());
    for sound in p.rt.take_sounds() {
        match sound {
            vy_runtime::Sound::Sample { id, rate, bytes } => {
                p.mixer.add(TAB, id, rate, &bytes);
            }
            vy_runtime::Sound::Open { id, resource } => {
                p.mixer.open_file(TAB, id, resource);
            }
            // The runtime has a list only after a press (SPEC-M.3.2).
            vy_runtime::Sound::Scene { bytes } => {
                p.mixer.scene(TAB, &bytes);
            }
            vy_runtime::Sound::Drop { id } => p.mixer.drop_sound(TAB, id),
            vy_runtime::Sound::Play {
                id,
                left,
                right,
                pitch,
            } => {
                p.mixer.play(TAB, id, left, right, pitch);
            }
        }
    }
    // The last of what it asked is what it wants now: a release and a new
    // request in one call are a request (SPEC-E.2.2).
    match p.rt.take_lock_requests().last() {
        Some(true) => p.asks = HOST_LOCK,
        Some(false) => p.asks = HOST_LET_GO,
        None => {}
    }
    Ok(redraw)
}

/// What the page asked of the browser since this was last called (W3,
/// steps 2 and 3), as bits: [`HOST_LOCK`] it asks for the mouse lock,
/// [`HOST_LET_GO`] it let go of the lock or the runtime took it back
/// (Escape, a hidden tab: the browser lets go too), each told once; and
/// [`HOST_SOUNDING`] while anything it plays sounds, heard or silenced,
/// for the glue to feed the browser's output ([`webb_mix`]) and show it
/// (SPEC-F.2.8); [`HOST_GOING`] while its sound list goes on, heard or not,
/// for the glue to let its time go by; [`HOST_FETCH`] while requests of its
/// rooms wait for the main thread ([`webb_fetch_next`]); and [`HOST_ID`] while requests
/// for an assertion do ([`webb_id_next`]).
#[no_mangle]
pub extern "C" fn webb_host() -> i32 {
    with_page(|p| {
        let asks = std::mem::take(&mut p.asks);
        let sounding = if p.mixer.in_mix(TAB) {
            HOST_SOUNDING
        } else {
            0
        };
        let going = if p.mixer.going(TAB) { HOST_GOING } else { 0 };
        let fetch = if p.fetches.is_empty() { 0 } else { HOST_FETCH };
        let id = if p.ids.is_empty() { 0 } else { HOST_ID };
        asks | sounding | going | fetch | id
    })
    .unwrap_or(0)
}

/// How many parts still on their way the page has asked about since this
/// was last called, their hashes as a JSON list in `out`, for the glue to
/// fetch first ([`Page::asked_for`], SPEC-M.4.3).
#[no_mangle]
pub extern "C" fn webb_wants() -> i32 {
    let asked = with_page(Page::asked_for).unwrap_or_default();
    if !asked.is_empty() {
        let list: Vec<String> = asked.iter().map(|h| format!("\"{h}\"")).collect();
        out(format!("[{}]", list.join(",")).into_bytes());
    }
    asked.len() as i32
}

/// The next request the page made of its own rooms (W4, stage B), for
/// the main thread to make with the browser's `fetch`: its id, with its
/// method (`vy_abi::method`) in `args[1]`, and in `out` the URL's length
/// (four bytes, little-endian), the URL and the body; -1 when none waits.
#[no_mangle]
pub extern "C" fn webb_fetch_next() -> i32 {
    with_page(|p| {
        if p.fetches.is_empty() {
            return -1;
        }
        let f = p.fetches.remove(0);
        let mut bytes = (f.url.len() as u32).to_le_bytes().to_vec();
        bytes.extend_from_slice(f.url.as_bytes());
        bytes.extend_from_slice(&f.body);
        out(bytes);
        io().args[1] = u64::from(f.method as u32);
        f.id
    })
    .unwrap_or(-1)
}

/// The most bytes of a response the page may be given
/// (`MAX_FETCH_RESPONSE_BYTES`, SPEC-5.2.7): the main thread reads one
/// byte past it, and the runtime answers `E_TOO_LARGE` for that.
#[no_mangle]
pub extern "C" fn webb_fetch_cap() -> u32 {
    vy_abi::limits::MAX_FETCH_RESPONSE_BYTES
}

/// The browser's answer to the page's request `id` (W4, stage B,
/// SPEC-7.2.6): `status` the HTTP status, or a negative code (`E_NET`
/// when the browser got no answer: no connection, or a redirect, which is
/// not followed), and the body's `len` bytes at `ptr`. `FETCH_DONE`
/// through the client's call order; an answer to a request the page has
/// cancelled is nothing. As [`webb_event`].
#[no_mangle]
pub unsafe extern "C" fn webb_fetch_done(id: i32, status: i32, ptr: *const u8, len: u32) -> i32 {
    let body = std::slice::from_raw_parts(ptr, len as usize).to_vec();
    with_page(|p| {
        if p.live && p.rt.is_suspended() {
            p.resting.push(Held::Fetched(id, status, body));
            return 0;
        }
        let done = p.rt.fetch_complete(id, status, body);
        match done.and_then(|redraw| Ok(settle(p)? || redraw.unwrap_or(false))) {
            Ok(redraw) => i32::from(redraw),
            Err(e) => failed(e),
        }
    })
    .unwrap_or(-1)
}

/// What the main thread can give of `identity` to the next package loaded
/// (W4, step C, SPEC-7.2.7): 0 nothing (the site is not its own ID
/// service, or the browser is not paired with it), 1 the user is to be
/// asked first (SPEC-G.2.1), 2 the user has said yes for the site. The
/// page gets it only when it asks for `identity` and has its own rooms
/// ([`own_rooms`]); then it may also reach the ID service's nonce and its
/// own keeping.
#[no_mangle]
pub extern "C" fn webb_id_offer(grant: i32) {
    ID_OFFER.with(|o| o.set(id_grant(grant)));
}

fn id_grant(grant: i32) -> IdGrant {
    match grant {
        1 => IdGrant::Ask,
        2 => IdGrant::On,
        _ => IdGrant::Off,
    }
}

fn grant_of(grant: IdGrant) -> i32 {
    match grant {
        IdGrant::Off => 0,
        IdGrant::Ask => 1,
        IdGrant::On => 2,
    }
}

/// The next request for an assertion the page made (SPEC-G.2.2), for the
/// main thread to ask the user and sign: its id, with `args[1]` 1 when
/// the page had a press within the window when it asked (the main thread
/// tests its own as well, SPEC-G.2.5), and the challenge in `out`; -1
/// when none waits.
#[no_mangle]
pub extern "C" fn webb_id_next() -> i32 {
    with_page(|p| {
        if p.ids.is_empty() {
            return -1;
        }
        let r = p.ids.remove(0);
        out(r.challenge);
        io().args[1] = u64::from(r.pressed);
        r.id
    })
    .unwrap_or(-1)
}

/// The answer to the page's request `id` for an assertion (SPEC-G.2.3):
/// `status` 0 and the assertion's `len` bytes at `ptr`, or a code
/// (`E_DENIED`, `E_NET`). `ID_SIGNED` through the client's call order; an
/// answer to a request that does not wait is nothing. As [`webb_event`].
#[no_mangle]
pub unsafe extern "C" fn webb_id_done(id: i32, status: i32, ptr: *const u8, len: u32) -> i32 {
    let bytes = std::slice::from_raw_parts(ptr, len as usize).to_vec();
    with_page(|p| {
        if p.live && p.rt.is_suspended() {
            p.resting.push(Held::Signed(id, status, bytes));
            return 0;
        }
        let answer = if status == 0 {
            Ok(&bytes[..])
        } else {
            Err(status)
        };
        let done = p.rt.id_signed(id, answer);
        match done.and_then(|redraw| Ok(settle(p)? || redraw)) {
            Ok(redraw) => i32::from(redraw),
            Err(e) => failed(e),
        }
    })
    .unwrap_or(-1)
}

/// What the page may ask of `identity` from now on (SPEC-G.2.6), as
/// [`webb_id_offer`] numbers it: 2 when the user said yes, 0 when the
/// browser was unpaired. The page is told with `CAPABILITY` 7. A page
/// that was never offered `identity` is not given it here. As
/// [`webb_event`].
#[no_mangle]
pub extern "C" fn webb_identity(grant: i32) -> i32 {
    let grant = id_grant(grant);
    with_page(|p| {
        if p.id_paths.is_none() {
            return 0;
        }
        if p.live && p.rt.is_suspended() {
            p.resting.push(Held::Identity(grant));
            return 0;
        }
        let told = p.rt.set_identity(grant);
        match told.and_then(|redraw| Ok(settle(p)? || redraw)) {
            Ok(redraw) => i32::from(redraw),
            Err(e) => failed(e),
        }
    })
    .unwrap_or(-1)
}

/// What the page may ask of `identity` from now on, without telling it:
/// after the user said no for this visit (SPEC-G.2.2: `id_sign` is then
/// `E_DENIED`).
#[no_mangle]
pub extern "C" fn webb_id_grant(grant: i32) {
    with_page(|p| {
        if p.id_paths.is_some() {
            p.rt.set_id_grant(id_grant(grant));
        }
    });
}

/// Text a key gave in the browser (W4, stage B, SPEC-7.2.6): the `len`
/// bytes at `ptr`, one character, as `TEXT_INPUT`, when the page was
/// granted `ime`. Anything else is dropped: no text without `ime`, and
/// none that is more than one character or a control character (the
/// glue gives only what a key gives, never a paste). As [`webb_event`];
/// 0 for text that is dropped.
#[no_mangle]
pub unsafe extern "C" fn webb_text(ptr: *const u8, len: u32) -> i32 {
    let Ok(text) = std::str::from_utf8(std::slice::from_raw_parts(ptr, len as usize)) else {
        return 0;
    };
    let mut chars = text.chars();
    let one = matches!((chars.next(), chars.next()), (Some(c), None) if !c.is_control());
    with_page(|p| {
        if !p.ime || !one {
            return 0;
        }
        if p.live && p.rt.is_suspended() {
            if p.resting.len() < MAX_RESTING_EVENTS {
                p.resting.push(Held::Text(text.to_string()));
            }
            return 0;
        }
        let given = p.rt.text_input(text);
        match given.and_then(|redraw| Ok(settle(p)? || redraw)) {
            Ok(redraw) => i32::from(redraw),
            Err(e) => failed(e),
        }
    })
    .unwrap_or(-1)
}

/// The browser's answer to the page's mouse lock (W3, step 2,
/// SPEC-7.2.4), at the browser's clock `ms`: `locked` 1 when the canvas
/// has the pointer, or 0 with `why` as `b` of `POINTER_LOCK` (SPEC-E.2.2):
/// 3 when the main thread's checks (SPEC-E.2.7) or the browser refused a
/// request, 4 where the browser cannot lock the mouse at all, 1 when the
/// user let go with Escape and 2 when the browser took it back (a hidden
/// tab, a window without the focus). Delivered through the client's call
/// order, which gives the page only what answers what it knows: a lock it
/// no longer asks for, or a release of a lock it has let go of, is
/// dropped. As [`webb_event`].
#[no_mangle]
pub extern "C" fn webb_lock(locked: i32, why: i32, ms: f64) -> i32 {
    webb_set_clock(ms);
    let (a, b) = if locked != 0 { (1, 0) } else { (0, why) };
    webb_event(event::POINTER_LOCK, a, b, 0, 0)
}

/// The locked mouse moved by `dx`, `dy`: the browser's `movementX` and
/// `movementY`, in CSS pixels, as SPEC-11.3.5 says a unit is to be about
/// (SPEC-7.2.4), with the browser's `buttons` and `modifiers` held.
/// `POINTER_DELTA`, which the runtime sums until the next frame and gives
/// a page only while the mouse is locked for it (SPEC-E.2.3). As
/// [`webb_event`].
#[no_mangle]
pub extern "C" fn webb_delta(dx: f32, dy: f32, held: i32, modifiers: i32) -> i32 {
    webb_event(
        event::POINTER_DELTA,
        x100(dx),
        x100(dy),
        buttons(held),
        modifiers,
    )
}

/// Whether the page is heard (W3, step 3, SPEC-7.2.5): its tab shown and
/// the document with the focus. When it is not, everything it plays falls
/// silent and does not go on, and a play meanwhile plays nothing
/// (SPEC-F.2.6); its answers are the same either way (SPEC-F.2.7).
#[no_mangle]
pub extern "C" fn webb_audible(on: i32) {
    with_page(|p| p.mixer.set_audible((on != 0).then_some(TAB)));
}

/// The user silences the page (`on` 1) or lets it sound again (0), from
/// the web view's own row (SPEC-F.2.8): what it plays goes on unheard.
#[no_mangle]
pub extern "C" fn webb_mute(on: i32) {
    with_page(|p| p.mixer.set_muted(TAB, on != 0));
}

/// The user hears `percent` hundredths of the page (SPEC-11.3.6). No page
/// is told.
#[no_mangle]
pub extern "C" fn webb_volume(percent: i32) {
    with_page(|p| p.mixer.set_volume(TAB, percent.clamp(0, 100) as u8));
}

/// The user listens to speakers (0), in headphones (1) or in mono (2)
/// (SPEC-11.3.15). No page is told.
#[no_mangle]
pub extern "C" fn webb_listening(way: i32) {
    let listening = match way {
        1 => vy_audio::Listening::Headphones,
        2 => vy_audio::Listening::Mono,
        _ => vy_audio::Listening::Speakers,
    };
    with_page(|p| p.mixer.choose_listening(Some(listening)));
}

/// The next `frames` frames of the page's mix, at most a second of them
/// (`vy_audio::RATE`), as the window mixes them (SPEC-11.3.6): left and
/// right in turn, 16 bits signed, little-endian, in `out`. The frames
/// mixed.
#[no_mangle]
pub extern "C" fn webb_mix(frames: u32) -> u32 {
    let n = frames.min(vy_audio::RATE) as usize;
    let mut pcm = vec![0i16; 2 * n];
    with_page(|p| p.mixer.mix(&mut pcm));
    out(pcm.iter().flat_map(|s| s.to_le_bytes()).collect());
    n as u32
}

/// Let `frames` of the mix go by unheard, where the browser plays none of
/// it: what plays ends on the browser's clock as if it were heard
/// (SPEC-F.2.8).
#[no_mangle]
pub extern "C" fn webb_skip(frames: u32) {
    with_page(|p| p.mixer.skip(u64::from(frames)));
}

/// The next page loaded is shown in a browser (W2). Its `random` is the
/// client's ChaCha20 keyed by the 32 bytes at `key`, which the glue takes
/// from the browser's CSPRNG (`crypto.getRandomValues`) for each page, as
/// the client keys it from the system's entropy; its clock is the
/// browser's, set by [`webb_set_clock`] before each call into it, as the
/// shell passes its monotonic clock (SPEC-5.2.11); and what it asks of
/// the mouse lock and of sound is taken by [`settle`]. Without it a
/// page runs on the headless clock and the seeded generator, frame by
/// frame, as `vy-cli` runs the conformance cases. 0, or -1 for a key that
/// is not 32 bytes.
#[no_mangle]
pub unsafe extern "C" fn webb_live(key: *const u8, len: u32) -> i32 {
    if len != 32 {
        return -1;
    }
    let mut seed = [0u8; 32];
    seed.copy_from_slice(std::slice::from_raw_parts(key, 32));
    // The glue's copy, in memory it got from `webb_alloc`, is not left
    // behind.
    std::ptr::write_bytes(key.cast_mut(), 0, 32);
    LIVE.with(|l| l.set(Some(seed)));
    0
}

/// 1 while the page rests after its forced `vy_suspend` (SPEC-5.3.3).
#[no_mangle]
pub extern "C" fn webb_suspended() -> i32 {
    with_page(|p| i32::from(p.rt.is_suspended())).unwrap_or(0)
}

/// The end of a live page's rest (SPEC-11.3.10, the client's measure:
/// 250 ms, kept by the glue): it runs again, its budget counted afresh,
/// and is given what came meanwhile, in order. 1 when it wants a frame,
/// 0 when not, or -1 or -2.
#[no_mangle]
pub extern "C" fn webb_wake() -> i32 {
    let held = with_page(|p| {
        p.rt.wake();
        std::mem::take(&mut p.resting)
    })
    .unwrap_or_default();
    let mut redraw = 0;
    for h in held {
        let s = match h {
            Held::Event([kind, a, b, c, d]) => webb_event(kind, a, b, c, d),
            Held::Tap(down, x, y) => tap(down, x, y),
            // SAFETY: the bytes are this call's own.
            Held::Text(text) => unsafe { webb_text(text.as_ptr(), text.len() as u32) },
            Held::Fetched(id, status, body) => unsafe {
                webb_fetch_done(id, status, body.as_ptr(), body.len() as u32)
            },
            Held::Signed(id, status, bytes) => unsafe {
                webb_id_done(id, status, bytes.as_ptr(), bytes.len() as u32)
            },
            Held::Identity(grant) => webb_identity(grant_of(grant)),
        };
        match s {
            s if s < 0 => return s,
            s => redraw |= s,
        }
    }
    redraw | with_page(|p| i32::from(p.rt.wants_frame())).unwrap_or(0)
}

/// The tab was hidden (`visible` 0) or shown again (1), at the browser's
/// clock `ms`, as the shell tells a page (`vy-shell`, `tab.rs`): the
/// clock first; hidden, `vy_suspend` so that the page may put its state
/// away (SPEC-5.1.5) and then `VISIBILITY` 0; shown, `VISIBILITY` 1 (and
/// the next `dt_ms` is 0, SPEC-5.1.2). A page that rests is woken when
/// its tab is hidden, as in the client (SPEC-11.3.10). 1 when the page
/// wants a frame, 0 when not, or -1 or -2.
#[no_mangle]
pub extern "C" fn webb_visibility(visible: i32, ms: f64) -> i32 {
    webb_set_clock(ms);
    if visible != 0 {
        return webb_event(event::VISIBILITY, 1, 0, 0, 0);
    }
    if webb_suspended() == 1 {
        let woken = webb_wake();
        if woken < 0 {
            return woken;
        }
    }
    with_page(|p| {
        // A hidden page is not heard (SPEC-F.2.6), whatever the glue says
        // next; shown, the glue says when it is heard again.
        p.mixer.set_audible(None);
        let locked = p.rt.locked();
        let hidden =
            p.rt.suspend()
                .and_then(|_| p.rt.event(event::VISIBILITY, 0, 0, 0, 0));
        lock_moved(p, locked);
        match hidden.and_then(|redraw| Ok(settle(p)? || redraw)) {
            Ok(redraw) => i32::from(redraw),
            Err(e) => failed(e),
        }
    })
    .unwrap_or(-1)
}

/// The browser's monotonic clock for a live page, in ms since it was
/// opened; a value that goes backwards is ignored (`Runtime::set_clock_ms`).
#[no_mangle]
pub extern "C" fn webb_set_clock(ms: f64) {
    with_page(|p| p.rt.set_clock_ms(ms as i64));
}

/// `vy_resize` through the client's call order (SPEC-5.1.4): the
/// browser's window changed size or pixel ratio. 0, or -1 or -2.
#[no_mangle]
pub extern "C" fn webb_resize(width: u32, height: u32, scale: f32) -> i32 {
    with_page(|p| match p.rt.resize(width, height, scale) {
        Ok(()) => 0,
        Err(e) => failed(e),
    })
    .unwrap_or(-1)
}

/// The modifier bits of SPEC-A.5.1 for the browser's `shiftKey`,
/// `ctrlKey`, `altKey` and `metaKey` (each 0 or 1), as `vy-shell` makes
/// them of `winit`'s state.
#[no_mangle]
pub extern "C" fn webb_modifiers(shift: i32, ctrl: i32, alt: i32, meta: i32) -> i32 {
    use vy_abi::modifier;
    let bit = |on: i32, b: i32| if on != 0 { b } else { 0 };
    bit(shift, modifier::SHIFT)
        | bit(ctrl, modifier::CTRL)
        | bit(alt, modifier::ALT)
        | bit(meta, modifier::META)
}

/// The page's button (`vy_abi::button`) for the browser's
/// `PointerEvent.button` (0 main, 1 auxiliary, 2 secondary, 3 back,
/// 4 forward), as `vy-shell` names `winit`'s; `None` for another, which
/// no page is given.
fn button(browser: i32) -> Option<i32> {
    use vy_abi::button;
    match browser {
        0 => Some(button::PRIMARY),
        1 => Some(button::MIDDLE),
        2 => Some(button::SECONDARY),
        3 => Some(button::BACK),
        4 => Some(button::FORWARD),
        _ => None,
    }
}

/// The held buttons of `POINTER_MOVE.c` (`vy_abi::button::mask` of each)
/// for the browser's `PointerEvent.buttons` (1 main, 2 secondary,
/// 4 auxiliary, 8 back, 16 forward).
fn buttons(browser: i32) -> i32 {
    use vy_abi::button;
    [
        (1, button::PRIMARY),
        (2, button::SECONDARY),
        (4, button::MIDDLE),
        (8, button::BACK),
        (16, button::FORWARD),
    ]
    .iter()
    .filter(|(bit, _)| browser & bit != 0)
    .fold(0, |held, &(_, b)| held | button::mask(b))
}

/// Logical pixels × 100, as the shell rounds them.
fn x100(v: f32) -> i32 {
    (v * 100.0).round() as i32
}

/// The browser's pointer over the page, at `x`, `y` in logical pixels
/// from its top left, as `vy-shell` delivers its own: `what` 0 moved
/// (`arg` the browser's `buttons`), 1 a button down and 2 up (`arg` the
/// browser's `button`), 3 left the page. A press moves the host's focus
/// first (SPEC-10.3.1). -3 for a button the page is not given; otherwise
/// as [`webb_event`].
#[no_mangle]
pub extern "C" fn webb_pointer(what: i32, x: f32, y: f32, arg: i32, modifiers: i32) -> i32 {
    let (kind, c) = match what {
        0 => (event::POINTER_MOVE, buttons(arg)),
        1 | 2 => {
            let Some(b) = button(arg) else {
                return -3;
            };
            let kind = if what == 1 {
                event::POINTER_DOWN
            } else {
                event::POINTER_UP
            };
            (kind, b)
        }
        3 => return webb_event(event::POINTER_LEAVE, 0, 0, 0, 0),
        _ => return -3,
    };
    webb_event(kind, x100(x), x100(y), c, modifiers)
}

/// The browser's wheel: `SCROLL` with the distance the view moves, `dx`
/// and `dy` in logical pixels, or in lines when `lines` is 1 (SPEC
/// bilaga A). The browser's `deltaX` and `deltaY` already say how far
/// the view moves; `winit`'s say how far the content does, and the shell
/// turns them round.
#[no_mangle]
pub extern "C" fn webb_wheel(dx: f32, dy: f32, lines: i32, modifiers: i32) -> i32 {
    webb_event(
        event::SCROLL,
        x100(dx),
        x100(dy),
        i32::from(lines != 0),
        modifiers,
    )
}

/// The client's own shortcuts, which it never gives a page (`vy-shell`,
/// `Shell::key`): with Ctrl or Cmd (Ctrl not with Alt, which is AltGr)
/// L, F, T, W, Tab, M, `=`, keypad `+`, `-`, keypad `-`, 0 and keypad 0;
/// with Alt the left and right arrows; and F5, F11 and F12 whatever is
/// held. And F6, the browser's way to its address bar. In the web view
/// the browser keeps them all (Ctrl+L and Cmd+L, F6 and F12 are the way
/// out of the canvas), and no page is given them, as in the client.
///
/// With `lock` (the mouse is locked, or a Ctrl key held since it was let
/// go) a key with Ctrl is the page's when it is the page's without
/// (SPEC-F.3.1, SPEC-11.3.7, SPEC-7.2.4), but Ctrl+M, which silences the
/// page; Meta is no Ctrl, and its chords stay the browser's. The browser
/// still keeps those it never gives a page (Ctrl+W, Ctrl+T and Ctrl+N
/// among them): they never come here.
fn browsers_key(code: i32, modifiers: i32, lock: bool) -> bool {
    use vy_abi::modifier;
    let alt = modifiers & modifier::ALT != 0;
    let ctrl = modifiers & modifier::CTRL != 0 && !alt;
    let meta = modifiers & modifier::META != 0;
    let named = |names: &[&str]| names.iter().any(|n| vy_keys::hid_code(n) == Some(code));
    let command = if lock {
        meta || ctrl && named(&["KeyM"])
    } else {
        ctrl || meta
    };
    named(&["F5", "F6", "F11", "F12"])
        || command
            && named(&[
                "KeyL",
                "KeyF",
                "KeyT",
                "KeyW",
                "Tab",
                "KeyM",
                "Equal",
                "NumpadAdd",
                "Minus",
                "NumpadSubtract",
                "Digit0",
                "Numpad0",
            ])
        || alt && named(&["ArrowLeft", "ArrowRight"])
}

/// The left and right Ctrl keys (USB HID 224 and 228).
const CTRL_KEYS: [i32; 2] = [224, 228];

/// A key of the browser's keyboard: the `KeyboardEvent.code` at
/// `ptr`/`len`, looked up in the client's table (`vy_keys`, the one
/// `vy-shell` uses) and delivered as `KEY_DOWN` or `KEY_UP` with
/// `modifiers` ([`webb_modifiers`]) and, for a key held down, `repeat`
/// (SPEC-5.2.6) through [`webb_event`]: Tab moves the host's focus there
/// (SPEC-10.3.1). -3 for a key the table does not name and -4 for one of
/// [`browsers_key`], and for the release of a key whose press was one:
/// neither goes to the page. Otherwise as `webb_event`.
#[no_mangle]
pub unsafe extern "C" fn webb_key(
    ptr: *const u8,
    len: u32,
    down: i32,
    repeat: i32,
    modifiers: i32,
) -> i32 {
    let name = std::str::from_utf8(std::slice::from_raw_parts(ptr, len as usize)).unwrap_or("");
    let Some(code) = vy_keys::hid_code(name) else {
        return -3;
    };
    let kept = with_page(|p| {
        // The Ctrl keys as the page is given them, for the lock's rule.
        if let Some(i) = CTRL_KEYS.iter().position(|&k| k == code) {
            p.ctrl[i] = down != 0;
            if !p.ctrl.iter().any(|&held| held) {
                p.ctrl_from_lock = false;
            }
        }
        let lock = p.rt.locked() || p.ctrl_from_lock;
        if down != 0 && browsers_key(code, modifiers, lock) {
            if !p.kept.contains(&code) {
                p.kept.push(code);
            }
            return true;
        }
        if down == 0 && p.kept.contains(&code) {
            p.kept.retain(|k| *k != code);
            return true;
        }
        false
    });
    if kept == Some(true) {
        return -4;
    }
    if down != 0 {
        webb_event(event::KEY_DOWN, code, modifiers, i32::from(repeat != 0), 0)
    } else {
        webb_event(event::KEY_UP, code, modifiers, 0, 0)
    }
}

/// Fuel the last frame used, host work included.
#[no_mangle]
pub extern "C" fn webb_frame_fuel() -> i64 {
    with_page(|p| p.rt.last_frame().fuel as i64).unwrap_or(0)
}

/// 1 when the page wants a frame.
#[no_mangle]
pub extern "C" fn webb_wants_frame() -> i32 {
    with_page(|p| i32::from(p.rt.wants_frame())).unwrap_or(0)
}

/// The display list of the last frame: its bytes in `out`.
#[no_mangle]
pub extern "C" fn webb_display_list() -> u32 {
    with_page(|p| {
        let bytes = p.rt.display_list().to_vec();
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
        let list = p.rt.display_list().to_vec();
        let (text, images) = p.rt.raster_parts();
        match vy_render::render(&list, width, height, scale, text, images) {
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

/// Draw the last frame for the browser's canvas (W2) as the client's
/// window draws it: `vy_render::Renderer`, which gives the reference's
/// bytes and draws only the pixels the list changed since the last
/// frame, here on one thread, and tells the page's budget what the
/// drawing took (SPEC-5.3.3), as the window does. The changed rectangle
/// in `args[0..4]` (x, y, width, height, physical pixels) and 1; 0 when
/// nothing changed; -1 with why in `out`. The pixels are
/// [`webb_present_pixels`], the whole canvas.
#[no_mangle]
pub extern "C" fn webb_present(width: u32, height: u32, scale: f32) -> i32 {
    with_page(|p| {
        let list = p.rt.display_list().to_vec();
        let renderer = p
            .renderer
            .get_or_insert_with(|| vy_render::Renderer::with_bands(1));
        let (text, images) = p.rt.raster_parts();
        let report = match renderer.render(&list, width, height, scale, text, images) {
            Ok(report) => report,
            Err(e) => {
                out(e.to_string().into_bytes());
                return -1;
            }
        };
        let redrawn = renderer.info().redrawn;
        // A page that rests or has ended is not charged.
        let _ = p.rt.raster_report(&report);
        match redrawn {
            Some(rect) => {
                for (arg, v) in io().args.iter_mut().zip(rect) {
                    *arg = u64::from(v);
                }
                1
            }
            None => 0,
        }
    })
    .unwrap_or(-1)
}

/// The pixels of the last [`webb_present`], RGBA row by row from the
/// top, the whole canvas.
#[no_mangle]
pub extern "C" fn webb_present_pixels() -> *const u8 {
    with_page(|p| {
        p.renderer
            .as_ref()
            .map_or(std::ptr::null(), |r| r.image().data.as_ptr())
    })
    .unwrap_or(std::ptr::null())
}

/// True when `wasm` imports `vy.dl_scene`: the page draws with the 3D
/// layer (SPEC-D.4.1). A module the parser cannot read imports nothing
/// here; `Runtime::load_with` refuses it anyway.
fn imports(wasm: &[u8], what: &str) -> bool {
    for payload in wasmparser::Parser::new(0).parse_all(wasm) {
        let Ok(wasmparser::Payload::ImportSection(imports)) = payload else {
            continue;
        };
        return imports
            .into_iter()
            .flatten()
            .any(|i| i.module == "vy" && i.name == what);
    }
    false
}

/// 1 when the loaded page draws with the 3D layer (it imports
/// `dl_scene`): the web view draws it with WebGL 2 (W3, docs/webb/W3.md),
/// through `webb_gpu_start` and `webb_present_gl`; 0 when not.
#[no_mangle]
pub extern "C" fn webb_scene() -> i32 {
    with_page(|p| i32::from(p.scene)).unwrap_or(0)
}

/// Build the window's GPU path (`vy_render::gl::GlRaster`) on the WebGL 2
/// context the glue made for this page's canvas in the Worker (W3), as
/// the window builds it on its own context: with the shader's fill when
/// `fills` is 1, which the path checks against the reference before it
/// draws with it. 0, or -1 with why in `out` (a shader that did not
/// compile, a framebuffer that is not complete): the page is not drawn.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn webb_gpu_start(fills: i32) -> i32 {
    with_page(|p| {
        // SAFETY: the glue made the context on this Worker's canvas before
        // this call, and only this thread draws with it.
        match unsafe { vy_render::gl::GlRaster::new(&webgl::WebGl, fills != 0) } {
            Ok(raster) => {
                p.gpu = Some(raster);
                if p.linear {
                    ahead(p);
                }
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

/// Draw the last frame on the canvas with the GPU path (W3), as the
/// window draws a page: `Renderer::render_gl` into the page's framebuffer
/// (the 3D layer charged as the reference charges it, SPEC-D.4.1, and a
/// frame the path does not draw drawn by the CPU and uploaded), then
/// `GlRaster::present_page` onto the canvas, `width` × `height` physical
/// pixels: the page and nothing over it. The page's budget is told what the drawing took (SPEC-5.3.3).
/// 1, or -1 with why in `out`: a list the reference refuses, or GL that
/// failed (a lost context); the glue stops the page.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn webb_present_gl(width: u32, height: u32, scale: f32) -> i32 {
    with_page(|p| {
        let Some(raster) = p.gpu.as_mut() else {
            out(b"the GPU path was not started (webb_gpu_start)".to_vec());
            return -1;
        };
        let list = p.rt.display_list().to_vec();
        let renderer = p
            .renderer
            .get_or_insert_with(|| vy_render::Renderer::with_bands(1));
        let (text, images) = p.rt.raster_parts();
        let gl = &webgl::WebGl;
        let drawn = renderer.render_gl(gl, raster, &list, width, height, scale, text, images);
        let report = match drawn {
            Ok(report) => report,
            Err(e) => {
                out(e.to_string().into_bytes());
                return -1;
            }
        };
        if let Err(e) = raster.present_page(gl, width, height) {
            out(e.to_string().into_bytes());
            return -1;
        }
        // A page that rests or has ended is not charged.
        let _ = p.rt.raster_report(&report);
        1
    })
    .unwrap_or(-1)
}

/// How the last frame was drawn on the GPU path, as JSON in `out`: by the
/// GPU or by the CPU and uploaded, the context, the path's numbers for
/// the frame, and why the 3D layer is not drawn by the GPU if it is not;
/// `null` without the path.
#[cfg(target_arch = "wasm32")]
#[no_mangle]
pub extern "C" fn webb_gpu_info() {
    let json = with_page(|p| {
        let raster = p.gpu.as_ref()?;
        let s = raster.stats();
        let gpu = p.renderer.as_ref().is_some_and(|r| r.info().gpu);
        let failed = raster.layer3d_failed().map_or("null".into(), json_string);
        Some(format!(
            "{{\"gpu\":{gpu},\"version\":{},\"instances\":{},\"draws\":{},\"upload_bytes\":{},\"layer3d_failed\":{failed}}}",
            json_string(raster.version()),
            s.instances,
            s.draws,
            s.upload_bytes,
        ))
    })
    .flatten();
    out(json.unwrap_or_else(|| "null".into()).into_bytes());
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
        let text = p.rt.text_engine_mut();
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
            .rt
            .logs()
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
            p.rt.frames(),
            p.rt.now_ms(),
            p.rt.wants_frame(),
            p.rt.display_list().len(),
            p.rt.semantic_tree().len(),
            raster,
            json_strings(&logs)
        )
    })
    .unwrap_or_else(|| "null".into());
    out(json.into_bytes());
}

/// A manifest's `touch` (SPEC-8.1.2) as JSON, for the viewer that draws
/// the gamepad: `null` when the page says nothing of it.
fn json_touch(touch: Option<&vy_manifest::Touch>) -> String {
    let Some(t) = touch else {
        return "null".to_string();
    };
    let buttons: Vec<String> = t
        .buttons
        .iter()
        .map(|(button, label)| format!("{}:{}", json_string(button), json_string(label)))
        .collect();
    format!(
        "{{\"buttons\":{{{}}},\"no_stick\":{},\"no_look\":{},\"taps\":{}}}",
        buttons.join(","),
        t.no_stick,
        t.no_look,
        t.taps
    )
}

/// `item` as a JSON string.
fn json_string(item: &str) -> String {
    let list = json_strings(&[item.to_string()]);
    list[1..list.len() - 1].to_string()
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
