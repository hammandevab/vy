//! Host state behind the `vy` imports (SPEC §5.2) and the functions themselves.
//!
//! Everything outside pure computation and drawing is a capability
//! (SPEC-2.1.4): an import whose capability is not granted returns `E_DENIED`,
//! logs, and leaves the module running (SPEC-5.3.1). Time and randomness go
//! through the host (SPEC-2.1.5): the headless clock advances only per frame
//! and the random source is a seeded generator.
//!
//! Two rules protect the host from the module (SPEC-9.3.1):
//!
//! - **Every copy out of module memory is capped.** [`slice`] and [`string`]
//!   are the only readers of `(ptr, len)` and both take the cap from
//!   `vy_abi::limits`; a `len` above it is `E_ARG`, logged with the cap, and
//!   nothing is copied. The semantic tree and the display list together hold
//!   at most `MAX_FRAME_TEXT_BYTES` of text per frame.
//! - **Host work costs fuel.** Every byte the host shapes, encodes, copies or
//!   generates on the module's behalf is charged against the same fuel that
//!   pays for wasm instructions, so expensive imports cannot bypass the 8 ms
//!   budget (SPEC-5.3.3): at [`crate::FUEL_PER_DRAW_BYTE`] what a `dl_*`
//!   call reads and writes for the display list, at
//!   [`crate::FUEL_PER_HOST_BYTE`] everything else. Decoding a package
//!   resource is the exception: a cost bounded by the manifest and, for
//!   what is decoded again, by a pace (SPEC-9.3.11), charged to nobody
//!   (SPEC-6.5.1).
//!
//! The imports are plain functions of the host state, the page's memory
//! ([`PageMemory`], when the import reads or writes it) and the import's
//! own arguments. Nothing here knows the engine that runs the page:
//! `crate::wasm` links them into wasmtime and settles the fuel they owe.

// An import's arguments are the ABI's (SPEC §5.2), one parameter each.
#![allow(clippy::too_many_arguments)]

use crate::page::PageMemory;
use crate::rng::Rng;
use crate::{
    ClockSource, Transport, FUEL_PER_DRAW_BYTE, FUEL_PER_FILE_BYTE, FUEL_PER_HOST_BYTE,
    FUEL_PER_MODEL_BYTE, FUEL_PER_READ_BYTE, FUEL_PER_SCENE_BYTE, FUEL_PER_SOUND_BYTE,
    FUEL_PER_SOUND_FRAME, FUEL_PER_TRIANGLE,
};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::Arc;
use vy_abi::{cap, err, fit, level, limits, m3, method, snd, sprite, ABI_VERSION};
use vy_dl::DisplayList;
use vy_render::{pack_x100, ImageCache, TextEngine};

/// Storage behind `state_*` (SPEC-5.2.9): key to value. The headless host
/// keeps it in memory for the instance's life; the conformance runner hands
/// it from one instance to the next to prove persistence across `vy_suspend`
/// and a fresh `vy_init` (SPEC-5.1.5).
pub type Storage = BTreeMap<Vec<u8>, Vec<u8>>;
/// Storage quota the headless host applies when the caller names none:
/// 1 MB, the policy default of SPEC-8.2.3.
pub const DEFAULT_STORAGE_QUOTA_BYTES: u64 = 1 << 20;
/// Network bytes a page may move per minute of its clock, request bodies
/// and URLs plus response bodies (SPEC-9.3.1). The main process holds
/// the same budget for the tab, which it does not trust to keep this one.
pub const NET_BYTES_PER_MINUTE: u64 = 256 << 20;

/// A response the headless host serves for `fetch_begin` to one URL
/// (SPEC-5.2.7): what a conformance case declares as
/// `fetch = [{url, status, body}]`. The headless host has no transport;
/// a URL without a canned response is denied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CannedResponse {
    /// The exact URL `fetch_begin` must name.
    pub url: String,
    /// HTTP status delivered in `FETCH_DONE`.
    pub status: i32,
    /// The whole body, buffered before `FETCH_DONE` (SPEC-5.2.7).
    pub body: Vec<u8>,
}

/// One request from `fetch_begin` to the `fetch_read` that returns 0 or
/// the `fetch_cancel` that drops it (SPEC-5.2.7).
pub(crate) struct Fetch {
    pub(crate) id: i32,
    pub(crate) status: i32,
    pub(crate) body: Vec<u8>,
    /// Bytes `fetch_read` has copied so far.
    pub(crate) pos: usize,
    /// True once the response is in `body` (a canned one from the start;
    /// an external one from [`crate::Runtime::fetch_complete`]).
    pub(crate) answered: bool,
    /// True once `FETCH_DONE` has been delivered and the body is readable.
    pub(crate) delivered: bool,
}

/// A request a module made with `fetch_begin` under [`Transport::External`]
/// (SPEC-5.2.7): the host process performs it and answers with
/// [`crate::Runtime::fetch_complete`]. The capability, method, byte caps
/// (SPEC-9.3.2), origin gate (SPEC-5.2.8) and rate limit were checked
/// before it was queued.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FetchRequest {
    /// The `req_id` the module holds.
    pub id: i32,
    /// `vy_abi::method`: 0 GET, 1 POST, 2 PUT, 3 DELETE.
    pub method: i32,
    /// An `https://` URL, or `http://` to loopback ([`origin_of`]), within
    /// the manifest's `net` origins.
    pub url: String,
    /// Request body, at most `MAX_FETCH_BODY_BYTES`.
    pub body: Vec<u8>,
}

/// A `navigate` call the host accepted (SPEC-5.2.10) and the shell carries
/// out; `vy://` in the tab, `https://` in the system browser (SPEC-2.1.7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Navigation {
    /// The `vy://` or `https://` address.
    pub url: String,
    /// True to replace the current history entry instead of pushing one.
    pub replace: bool,
}

/// Origin of a URL a page may fetch: scheme, host and port, lower-cased
/// (SPEC-9.5.1). `https://` to any host, and plain `http://` only to a
/// loopback host (`localhost`, `127.0.0.1`, `[::1]`, with an optional
/// port), the one exception to TLS (SPEC-7.1.3); `None` for anything else.
pub fn origin_of(url: &str) -> Option<String> {
    let (scheme, rest) = if let Some(rest) = url.strip_prefix("https://") {
        ("https", rest)
    } else {
        ("http", url.strip_prefix("http://")?)
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = rest[..end].to_ascii_lowercase();
    if authority.is_empty() || (scheme == "http" && !is_loopback_authority(&authority)) {
        return None;
    }
    Some(format!("{scheme}://{authority}"))
}

/// Whether a page whose own address is `vy://<page_authority>/…` may make a
/// plain-http request to `origin` (as [`origin_of`] gives it): only to its
/// own loopback origin, so `vy://localhost:8081/` reaches
/// `http://localhost:8081` and nothing else, and no page from another
/// origin reaches a loopback service over plain http (SPEC-7.1.3,
/// SPEC-9.5.1). True for every `https://` origin: this is the plain-http
/// rule only. For the host process, which knows the page's address; the
/// tab process does not.
pub fn plain_http_allowed(origin: &str, page_authority: &str) -> bool {
    match origin.strip_prefix("http://") {
        None => true,
        Some(authority) => {
            is_loopback_authority(authority) && authority.eq_ignore_ascii_case(page_authority)
        }
    }
}

/// `localhost`, `127.0.0.1` or `[::1]`, optionally with `:<digits>`, and
/// nothing else (no user info, no other name that merely starts so).
fn is_loopback_authority(authority: &str) -> bool {
    let (host, port) = match authority.strip_prefix("[::1]") {
        Some(rest) => ("[::1]", rest),
        None => match authority.find(':') {
            Some(i) => (&authority[..i], &authority[i..]),
            None => (authority, ""),
        },
    };
    let port_ok = port.is_empty()
        || (port.len() > 1
            && port.starts_with(':')
            && port[1..].bytes().all(|b| b.is_ascii_digit()));
    port_ok && matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

/// Milliseconds the headless clock advances per completed frame.
pub const HEADLESS_FRAME_MS: i64 = 16;
/// Seed of the headless random source; fixed so renders repeat byte for byte.
pub const HEADLESS_RANDOM_SEED: u64 = 0x5EED_5EED_0000_0001;
/// Upper bound on retained log entries per instance.
pub const MAX_LOG_ENTRIES: usize = 10_000;
/// How long after a user gesture `clipboard_read` is allowed (SPEC-5.2.12).
pub const GESTURE_WINDOW_MS: i64 = 1000;

/// The mouse lock as the page knows it (SPEC appendix E).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lock {
    /// Not locked and not asked for.
    #[default]
    Off,
    /// Asked for; the answer has not been delivered.
    Asked,
    /// Locked for the page.
    On,
}

/// Capabilities granted to the instance (SPEC-8.2.1). All false by default:
/// the headless host grants only what the caller names (`vy-cli render
/// --grant`, `capabilities` in a conformance case).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// `fetch_*` to listed origins.
    pub net: bool,
    /// `state_*`.
    pub storage: bool,
    /// `clipboard_*`.
    pub clipboard: bool,
    /// 10 µs clock resolution.
    pub hires_time: bool,
    /// `ime_begin`/`ime_end`.
    pub ime: bool,
    /// Frames while hidden.
    pub persist_frame: bool,
}

impl Capabilities {
    /// Grant the capability with this canonical name (`vy_abi::cap::NAMES`);
    /// `false` for a name 1.0 does not define, which grants nothing
    /// (SPEC-8.2.1, SPEC-8.2.2).
    pub fn grant(&mut self, name: &str) -> bool {
        match cap::id(name) {
            Some(cap::NET) => self.net = true,
            Some(cap::STORAGE) => self.storage = true,
            Some(cap::CLIPBOARD) => self.clipboard = true,
            Some(cap::HIRES_TIME) => self.hires_time = true,
            Some(cap::IME) => self.ime = true,
            Some(cap::PERSIST_FRAME) => self.persist_frame = true,
            _ => return false,
        }
        true
    }

    /// Capabilities from a list of canonical names; `Err` names the first
    /// unknown one.
    pub fn from_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let mut caps = Self::default();
        for name in names {
            if !caps.grant(name) {
                return Err(name.to_string());
            }
        }
        Ok(caps)
    }

    /// True when the capability with this id (`vy_abi::cap`) is granted.
    pub fn has(&self, id: i32) -> bool {
        match id {
            cap::NET => self.net,
            cap::STORAGE => self.storage,
            cap::CLIPBOARD => self.clipboard,
            cap::HIRES_TIME => self.hires_time,
            cap::IME => self.ime,
            cap::PERSIST_FRAME => self.persist_frame,
            _ => false,
        }
    }

    /// Grant or revoke the capability with this id; `false` for an id 1.0
    /// does not define, which changes nothing.
    pub fn set(&mut self, id: i32, granted: bool) -> bool {
        let slot = match id {
            cap::NET => &mut self.net,
            cap::STORAGE => &mut self.storage,
            cap::CLIPBOARD => &mut self.clipboard,
            cap::HIRES_TIME => &mut self.hires_time,
            cap::IME => &mut self.ime,
            cap::PERSIST_FRAME => &mut self.persist_frame,
            _ => return false,
        };
        *slot = granted;
        true
    }

    /// The granted capabilities' canonical names, in id order.
    pub fn names(&self) -> Vec<&'static str> {
        cap::NAMES
            .into_iter()
            .filter(|n| self.has(cap::id(n).unwrap_or(0)))
            .collect()
    }
}

/// Who wrote a log entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogSource {
    /// The module via the `log` import.
    Module,
    /// The host, about the module (denied calls, bad arguments).
    Host,
}

/// One log line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    /// Origin.
    pub source: LogSource,
    /// Level as `vy_abi::level` numbers them: the module's argument to
    /// `log`, any value outside 0..=3 recorded as 3 (SPEC-5.2.1). Host
    /// entries are `WARN` for a refused call, and `DEBUG` for a call the
    /// headless host has no implementation for although its capability is
    /// granted, or for an outcome that is normal for the page (a key
    /// without a value).
    pub level: i32,
    /// Message text.
    pub message: String,
}

/// What a line of the page's log begins with when it is a mark: the name
/// of the part of the frame that begins there (`vy_sdk::span!`).
pub const MARK: &str = "span: ";
/// The most marks of one frame that are kept.
const MAX_MARKS: usize = 1024;

/// Where in a call the page put a mark, in fuel spent: when it called, and
/// when it got the word back. What lies between is what the mark cost.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mark {
    pub name: String,
    pub called: u64,
    pub back: u64,
}

/// A node of the semantic tree (SPEC-10.1.1).
#[derive(Clone, Debug, PartialEq)]
pub struct SemNode {
    /// Module-chosen id, unique per frame.
    pub id: i32,
    /// Parent id, 0 for roots.
    pub parent_id: i32,
    /// Role 1..=24 (SPEC-A.3.1).
    pub role: i32,
    /// Left, logical pixels.
    pub x: f32,
    /// Top, logical pixels.
    pub y: f32,
    /// Width, logical pixels.
    pub w: f32,
    /// Height, logical pixels.
    pub h: f32,
    /// Text content or accessible name.
    pub text: String,
}

/// A link rectangle registered with `link_register` (SPEC-5.2.10).
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    /// Module-chosen id.
    pub id: i32,
    /// Left, logical pixels.
    pub x: f32,
    /// Top, logical pixels.
    pub y: f32,
    /// Width, logical pixels.
    pub w: f32,
    /// Height, logical pixels.
    pub h: f32,
    /// Target address.
    pub url: String,
}

/// Mutable host state the rules keep for one instance; the engine that
/// runs the page holds it (`crate::wasm` for wasmtime).
pub struct Host {
    pub(crate) caps: Capabilities,
    pub(crate) dl: DisplayList,
    pub(crate) text: TextEngine,
    pub(crate) images: ImageCache,
    /// The package's raw data by resource id (SPEC-L.32.1).
    pub(crate) files: BTreeMap<i32, Arc<[u8]>>,
    /// The resources on their way (SPEC-M.4.1), true for one the page has
    /// asked about, and those it has asked about since they were last taken
    /// by whoever fetches them (SPEC-M.4.3).
    pub(crate) coming: BTreeMap<u16, bool>,
    pub(crate) asked: Vec<u16>,
    pub(crate) sem: Vec<SemNode>,
    /// Ids registered in `sem` this frame: the duplicate check of
    /// SPEC-5.2.13 must not scan the tree, or a legal frame of 65 536 nodes
    /// costs the host seconds that no fuel pays for (SPEC-5.3.3).
    pub(crate) sem_ids: HashSet<i32>,
    pub(crate) sem_text_bytes: usize,
    pub(crate) links: Vec<Link>,
    pub(crate) log: Vec<LogEntry>,
    /// The marks of the frame that runs, when they are kept
    /// ([`crate::Options::marks`]).
    pub(crate) marks: Option<Vec<Mark>>,
    /// The last call to `log` made a mark.
    marked: bool,
    pub(crate) clock_ms: i64,
    /// Start of the current network minute and the bytes counted in it
    /// (SPEC-9.3.1).
    pub(crate) net_minute: (i64, u64),
    /// Where the clock comes from: advanced per frame headless, set by
    /// the host process otherwise (SPEC-5.2.11).
    pub(crate) clock: ClockSource,
    pub(crate) rng: Rng,
    pub(crate) wants_frame: bool,
    pub(crate) exited: Option<i32>,
    pub(crate) keys_down: Vec<i32>,
    pub(crate) ime_rect: Option<(f32, f32, f32, f32)>,
    pub(crate) sem_full_logged: bool,
    /// Storage behind `state_*` when `storage` is granted (SPEC-5.2.9).
    pub(crate) state: Storage,
    /// Most bytes (keys and values together) `state` may hold (SPEC-9.3.1).
    pub(crate) state_quota: u64,
    /// Counts the changes to `state`: every `state_put` that stored a
    /// value and every `state_delete` that removed one. A host that saves
    /// the storage elsewhere compares it with the count it last saved at.
    pub(crate) state_revision: u64,
    /// Responses `fetch_begin` can be answered with (SPEC-5.2.7).
    pub(crate) canned: Vec<CannedResponse>,
    /// Origins the manifest lists under `net`, normalised with
    /// [`origin_of`]: the only origins `fetch_begin` reaches (SPEC-5.2.8).
    /// An entry that is not an `https://` origin names nothing a request
    /// can go to, and an empty list (no manifest, or one that names no
    /// origin) admits no origin at all.
    pub(crate) net_origins: Vec<String>,
    /// Open requests in the order they were begun.
    pub(crate) fetches: Vec<Fetch>,
    pub(crate) next_fetch_id: i32,
    /// How `fetch_begin` is served (SPEC-5.2.7).
    pub(crate) transport: Transport,
    /// Requests queued for the host process under [`Transport::External`],
    /// taken with [`crate::Runtime::take_fetch_requests`].
    pub(crate) fetch_requests: Vec<FetchRequest>,
    /// True when `navigate` is carried out by the host (SPEC-5.2.10);
    /// false in the headless host, where it is `E_DENIED`.
    pub(crate) navigation: bool,
    /// Accepted `navigate` calls, taken with [`crate::Runtime::take_navigations`].
    pub(crate) navigations: Vec<Navigation>,
    /// The headless clipboard, when the caller gave the host one
    /// (SPEC-5.2.12).
    pub(crate) clipboard: Option<Vec<u8>>,
    /// Clock reading of the last user gesture (a pointer press or release,
    /// a key, committed text), for the 1 s window of `clipboard_read`
    /// (SPEC-5.2.12); `None` before the first.
    pub(crate) last_gesture_ms: Option<i64>,
    /// True while the event being delivered is a copy gesture the user
    /// made in the page (Ctrl+C or Ctrl+X): `clipboard_write` then
    /// succeeds without the `clipboard` capability (SPEC-8.2.4);
    /// `clipboard_read` never does.
    pub(crate) copy_gesture: bool,
    /// The mouse lock as the page knows it (SPEC-E.2.2).
    pub(crate) lock: Lock,
    /// Clock reading of the last press (a `POINTER_DOWN`, or a `KEY_DOWN`
    /// that is not a repeat), and whether one has come since the last
    /// release by the user or the client (SPEC-E.2.1).
    pub(crate) press_ms: Option<i64>,
    pub(crate) pressed_since_release: bool,
    /// What the page asked of the lock that the host has not taken with
    /// [`crate::Runtime::take_lock_requests`], in order: true to lock,
    /// false to let go.
    pub(crate) lock_requests: Vec<bool>,
    /// The page let go of the lock in the call being made: the runtime
    /// delivers `POINTER_LOCK` 0, 0 after it (SPEC-E.2.2).
    pub(crate) lock_let_go: bool,
    /// Identity (SPEC appendix G): what the page may ask, the last id
    /// given, the request that waits for its answer, when ids were given
    /// in the last minute, and the requests the host has not taken with
    /// [`crate::Runtime::take_id_requests`].
    pub(crate) id_grant: IdGrant,
    pub(crate) id_last: i32,
    pub(crate) id_waiting: Option<i32>,
    /// Clock reading of the last press the page was given as an event
    /// and has not used for a question (SPEC-G.2.2): a press is good
    /// for one request the user is asked about. Not the lock's
    /// `press_ms`, which a Tab the page is never told of sets too.
    pub(crate) id_press_ms: Option<i64>,
    pub(crate) id_times: VecDeque<i64>,
    pub(crate) id_requests: Vec<IdRequest>,
    /// Brev (SPEC appendix J): what the page may ask, the last id given,
    /// the requests that wait for their answer, the last press not used
    /// for a question, when ids were given in the last minute, and the
    /// requests the host has not taken with
    /// [`crate::Runtime::take_msg_requests`].
    pub(crate) msg_grant: IdGrant,
    pub(crate) msg_last: i32,
    pub(crate) msg_waiting: Vec<i32>,
    pub(crate) msg_press_ms: Option<i64>,
    pub(crate) msg_times: VecDeque<i64>,
    pub(crate) msg_requests: Vec<MsgRequest>,
    /// Sealed text (SPEC appendix K): whether the page or its origin is
    /// sealed, and the handles, pairs and boxes it has; never a text.
    pub(crate) sealing: crate::Sealing,
    pub(crate) mirror: crate::sealed::Mirror,
    /// The page's sounds and what it asked to have played (SPEC appendix
    /// F).
    pub(crate) sounds: Sounds,
    /// The bytes of the last `clipboard_write` not yet taken with
    /// [`crate::Runtime::take_clipboard_write`]: a host process forwards
    /// every write, even one that repeats the value (the system clipboard
    /// may have changed in between).
    pub(crate) clipboard_written: Option<Vec<u8>>,
    /// Fuel owed for host work in the current import call; the engine
    /// settles it ([`Host::take_pending_fuel`]) before the call returns to
    /// the page.
    pending_fuel: u64,
    /// Fuel charged for host work since the last [`Host::take_host_fuel`].
    host_fuel: u64,
    /// Bytes [`slice`] has read from the page's memory in the import call
    /// being made: paid for at least [`crate::FUEL_PER_READ_BYTE`] each,
    /// refused or not.
    pub(crate) read_now: u64,
}

impl Host {
    /// Host state for one instance: everything in [`crate::Options`] except
    /// the memory cap, which the engine holds the page to, and the
    /// compilation cache, which only [`crate::Runtime::load`] uses.
    pub(crate) fn new(options: crate::Options) -> Self {
        let crate::Options {
            capabilities: caps,
            mut resources,
            coming,
            storage: state,
            storage_quota_bytes: state_quota,
            fetch: canned,
            net_origins,
            clipboard,
            abi_minor: _,
            memory_max_pages: _,
            compile_cache: _,
            clock,
            random,
            transport,
            navigation,
            identity,
            messaging,
            sealing,
            marks,
        } = options;
        // Raw data is the page's to read and never an image: its bytes go
        // here, and what the images keep of it has none.
        let files = (1..)
            .zip(&mut resources)
            .filter(|(_, r)| r.is_data())
            .map(|(id, r)| (id, std::mem::take(&mut r.bytes).into()))
            .filter(|(id, _)| !u16::try_from(*id).is_ok_and(|id| coming.contains(&id)))
            .collect();
        let mut images = ImageCache::new(resources);
        for &id in &coming {
            images.set_coming(id);
        }
        Self {
            caps,
            dl: DisplayList::new(),
            text: TextEngine::new(),
            images,
            files,
            coming: coming.into_iter().map(|id| (id, false)).collect(),
            asked: Vec::new(),
            sem: Vec::new(),
            sem_ids: HashSet::new(),
            sem_text_bytes: 0,
            links: Vec::new(),
            log: Vec::new(),
            marks: marks.then(Vec::new),
            marked: false,
            clock_ms: 0,
            net_minute: (0, 0),
            clock,
            rng: Rng::new(random),
            wants_frame: false,
            exited: None,
            keys_down: Vec::new(),
            ime_rect: None,
            sem_full_logged: false,
            state,
            state_quota,
            state_revision: 0,
            canned,
            net_origins: net_origins.iter().filter_map(|o| origin_of(o)).collect(),
            fetches: Vec::new(),
            next_fetch_id: 1,
            transport,
            fetch_requests: Vec::new(),
            navigation,
            navigations: Vec::new(),
            clipboard,
            last_gesture_ms: None,
            copy_gesture: false,
            lock: Lock::Off,
            press_ms: None,
            pressed_since_release: true,
            lock_requests: Vec::new(),
            lock_let_go: false,
            id_grant: identity,
            id_last: 0,
            id_waiting: None,
            id_press_ms: None,
            id_times: VecDeque::new(),
            id_requests: Vec::new(),
            msg_grant: messaging,
            msg_last: 0,
            msg_waiting: Vec::new(),
            msg_press_ms: None,
            msg_times: VecDeque::new(),
            msg_requests: Vec::new(),
            sealing,
            mirror: crate::sealed::Mirror::default(),
            sounds: Sounds::default(),
            clipboard_written: None,
            pending_fuel: 0,
            host_fuel: 0,
            read_now: 0,
        }
    }

    /// True when a press happened within the last second of the host's
    /// clock and after the last release by the user or the client
    /// (SPEC-E.2.1).
    fn recent_press(&self) -> bool {
        self.pressed_since_release
            && self
                .press_ms
                .is_some_and(|at| self.clock_ms - at <= GESTURE_WINDOW_MS)
    }

    /// Ask the host to lock or let go; a request that repeats the last
    /// one is not asked twice.
    pub(crate) fn ask_lock(&mut self, on: bool) {
        if self.lock_requests.last() != Some(&on) {
            self.lock_requests.push(on);
        }
    }

    /// True when a user gesture happened within the last second of the
    /// host's clock (SPEC-5.2.12).
    pub(crate) fn recent_gesture(&self) -> bool {
        self.last_gesture_ms
            .is_some_and(|at| self.clock_ms - at <= GESTURE_WINDOW_MS)
    }

    /// The open request with this id, or `E_ARG`.
    fn fetch_mut(&mut self, name: &str, req_id: i32) -> Result<&mut Fetch, i32> {
        if self.fetches.iter().any(|f| f.id == req_id) {
            Ok(self
                .fetches
                .iter_mut()
                .find(|f| f.id == req_id)
                .expect("checked above"))
        } else {
            self.host_log(format!("{name}: E_ARG (no open request {req_id})"));
            Err(err::E_ARG)
        }
    }

    pub(crate) fn log(&mut self, source: LogSource, level: i32, message: String) {
        if self.log.len() < MAX_LOG_ENTRIES {
            self.log.push(LogEntry {
                source,
                level,
                message,
            });
        }
    }

    /// The name in `text` when marks are kept ([`crate::Options::marks`])
    /// and it is one: it is then no line of the log.
    /// Only what is said at the lowest level: an error is a line whatever it
    /// begins with, and so is a mark past the most there is room for.
    fn is_mark(&mut self, lvl: i32, text: &str) -> bool {
        let (Some(marks), Some(name)) = (&mut self.marks, text.strip_prefix(MARK)) else {
            return false;
        };
        if lvl != level::DEBUG || marks.len() >= MAX_MARKS {
            return false;
        }
        marks.push(Mark {
            name: name.to_string(),
            called: 0,
            back: 0,
        });
        self.marked = true;
        true
    }

    /// The mark the last call to `log` made, for the engine to say when it
    /// was: only it knows the fuel.
    // Only the client's own engine calls it; the web view builds without.
    #[allow(dead_code)]
    pub(crate) fn new_mark(&mut self) -> Option<&mut Mark> {
        if !std::mem::take(&mut self.marked) {
            return None;
        }
        self.marks.as_mut()?.last_mut()
    }

    pub(crate) fn host_log(&mut self, message: String) {
        self.log(LogSource::Host, level::WARN, message);
    }

    /// Log a denied call and return `E_DENIED` (SPEC-5.3.1).
    fn denied(&mut self, name: &str, capability: &str) -> i32 {
        self.host_log(format!(
            "{name}: E_DENIED (capability `{capability}` not granted)"
        ));
        err::E_DENIED
    }

    /// `E_DENIED` for a call whose capability is granted but which the
    /// headless host cannot serve (no window to navigate, no clipboard, no
    /// transport without a canned response); logged at debug level, since
    /// it is the host's limitation and not the page's mistake.
    fn denied_headless(&mut self, name: &str, what: &str) -> i32 {
        self.log(
            LogSource::Host,
            level::DEBUG,
            format!("{name}: E_DENIED ({what}: not available in the headless host)"),
        );
        err::E_DENIED
    }

    /// Bytes `state` holds: keys and values together.
    fn state_bytes(&self) -> u64 {
        self.state
            .iter()
            .map(|(k, v)| (k.len() + v.len()) as u64)
            .sum()
    }

    /// Log a refusal and return its status code.
    pub(crate) fn refuse(&mut self, name: &str, fault: &Fault) -> i32 {
        self.report(name, fault);
        fault.code()
    }

    fn report(&mut self, name: &str, fault: &Fault) {
        match *fault {
            Fault::Code(err::OK) => {}
            Fault::Code(code) => self.host_log(format!("{name}: {}", err_name(code))),
            Fault::TooLong { what, len, cap } => self.host_log(format!(
                "{name}: E_ARG ({what} is {len} bytes, cap is {cap}; nothing copied)"
            )),
        }
    }

    /// Owe fuel for `bytes` of host work (see [`crate::FUEL_PER_HOST_BYTE`]).
    /// Count `bytes` against this minute's network budget (SPEC-9.3.1);
    /// false, and nothing counted, when they do not fit.
    pub(crate) fn net_admit(&mut self, bytes: u64) -> bool {
        if self.clock_ms.saturating_sub(self.net_minute.0) >= 60_000 {
            self.net_minute = (self.clock_ms, 0);
        }
        match self.net_minute.1.checked_add(bytes) {
            Some(total) if total <= NET_BYTES_PER_MINUTE => {
                self.net_minute.1 = total;
                true
            }
            _ => false,
        }
    }

    pub(crate) fn charge(&mut self, bytes: usize) {
        self.owe((bytes as u64).saturating_mul(FUEL_PER_HOST_BYTE));
    }

    /// Owe fuel for `bytes` a `dl_*` call read or wrote for the display
    /// list (see [`crate::FUEL_PER_DRAW_BYTE`]).
    pub(crate) fn charge_draw(&mut self, bytes: usize) {
        self.owe((bytes as u64).saturating_mul(FUEL_PER_DRAW_BYTE));
    }

    fn owe(&mut self, fuel: u64) {
        self.pending_fuel = self.pending_fuel.saturating_add(fuel);
        self.host_fuel = self.host_fuel.saturating_add(fuel);
    }

    /// Fuel owed for host work in the import call being made, for the
    /// engine to settle before the call returns to the page (SPEC-5.3.3);
    /// resets the debt. An engine that has spent the page's fuel with it
    /// stops the page as if an instruction had.
    ///
    /// A call owes at least [`crate::FUEL_PER_READ_BYTE`] for every byte
    /// it read from the page's memory (granskning 0122, fynd 1): a call
    /// refused after its read pays for the read, and one that already
    /// pays more for what it read pays nothing more.
    pub fn take_pending_fuel(&mut self) -> u64 {
        let floor = std::mem::take(&mut self.read_now).saturating_mul(FUEL_PER_READ_BYTE);
        if self.pending_fuel < floor {
            self.owe(floor - self.pending_fuel);
        }
        std::mem::take(&mut self.pending_fuel)
    }

    /// Fuel charged for host work since the last [`Host::take_host_fuel`],
    /// for a test; the counter stays.
    #[cfg(all(test, feature = "wasmtime"))]
    pub(crate) fn host_fuel(&self) -> u64 {
        self.host_fuel
    }

    /// Fuel charged for host work since the previous call; resets the counter.
    pub(crate) fn take_host_fuel(&mut self) -> u64 {
        std::mem::take(&mut self.host_fuel)
    }

    /// Start a new semantic tree (every `vy_frame`, SPEC-10.1.1).
    pub(crate) fn clear_sem(&mut self) {
        self.sem.clear();
        self.sem_ids.clear();
        self.mirror.new_frame();
        self.sem_text_bytes = 0;
        self.sem_full_logged = false;
    }

    /// Refuse `more` text bytes when the display list and the semantic tree
    /// together would hold more than `MAX_FRAME_TEXT_BYTES`.
    fn frame_text_room(&self, more: usize) -> Result<(), Fault> {
        let held = self.dl.text_bytes() + self.sem_text_bytes;
        if held + more > limits::MAX_FRAME_TEXT_BYTES as usize {
            return Err(Fault::Code(err::E_DL_FULL));
        }
        Ok(())
    }
}

/// Name of an ABI status code for log lines (`E_UNKNOWN` for one 1.0 does
/// not define).
pub fn err_name(code: i32) -> &'static str {
    err::name(code).unwrap_or("E_UNKNOWN")
}

/// Why an import refused a call: the ABI status code, plus the cap that was
/// hit when a `len` was too long, so the log line can say so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// A plain status code from appendix A.
    Code(i32),
    /// `len` exceeded a cap in `vy_abi::limits`; the code is `E_ARG`.
    TooLong {
        what: &'static str,
        len: i32,
        cap: u32,
    },
}

impl From<i32> for Fault {
    fn from(code: i32) -> Self {
        Fault::Code(code)
    }
}

impl Fault {
    pub(crate) fn code(&self) -> i32 {
        match self {
            Fault::Code(c) => *c,
            Fault::TooLong { .. } => err::E_ARG,
        }
    }
}

/// Bytes of module memory, or `E_ARG` when `len` is above `cap` or the
/// range is outside memory. The cap is tried first: the memory is asked
/// for nothing then, and for exactly `len` bytes otherwise. What is read
/// is counted in `host`, and the call pays for it whether it goes on to
/// succeed or is refused ([`Host::take_pending_fuel`]).
pub(crate) fn slice<'a>(
    host: &mut Host,
    mem: &'a dyn PageMemory,
    ptr: i32,
    len: i32,
    what: &'static str,
    cap: u32,
) -> Result<Cow<'a, [u8]>, Fault> {
    if ptr < 0 || len < 0 {
        return Err(Fault::Code(err::E_ARG));
    }
    if len as u32 > cap {
        return Err(Fault::TooLong { what, len, cap });
    }
    let bytes = mem
        .read(ptr as u32, len as u32)
        .ok_or(Fault::Code(err::E_ARG))?;
    host.read_now = host.read_now.saturating_add(bytes.len() as u64);
    Ok(bytes)
}

/// What [`slice`] tries before it reads, and nothing more: `E_ARG` when
/// `len` is above `cap` or the range is outside memory. Nothing is read,
/// so a rule can refuse for a reason that needs only the length (a quota)
/// before it copies a byte.
fn span(
    mem: &dyn PageMemory,
    ptr: i32,
    len: i32,
    what: &'static str,
    cap: u32,
) -> Result<(), Fault> {
    if ptr < 0 || len < 0 {
        return Err(Fault::Code(err::E_ARG));
    }
    if len as u32 > cap {
        return Err(Fault::TooLong { what, len, cap });
    }
    // A read of nothing at the range's end copies nothing (PageMemory).
    let end = (ptr as u32)
        .checked_add(len as u32)
        .ok_or(Fault::Code(err::E_ARG))?;
    match mem.read(end, 0) {
        Some(_) => Ok(()),
        None => Err(Fault::Code(err::E_ARG)),
    }
}

/// What a page may ask of identity (SPEC appendix G), as the client
/// has told the runtime ([`crate::Runtime::set_id_grant`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IdGrant {
    /// The manifest does not ask for `identity`, or the user has said no
    /// for the origin: `id_sign` is `E_DENIED` (SPEC-G.2.2).
    #[default]
    Off,
    /// The manifest asks, and the client has to ask the user something
    /// before it can answer: whether the page may know who the user is,
    /// or who the user is. `id_sign` then needs a press within the
    /// window (SPEC-G.2.2).
    Ask,
    /// The user has said yes for the origin and the client has an
    /// identity: `id_sign` is answered without a question.
    On,
}

/// A request for an assertion that the page got an id for (SPEC-G.2.2),
/// for the client to answer: [`crate::Runtime::take_id_requests`] hands
/// them over, and [`crate::Runtime::id_signed`] takes the answer. The
/// runtime has no key and makes no assertion (SPEC-G.2.5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdRequest {
    /// The request's id, `a` of its `ID_SIGNED`.
    pub id: i32,
    /// The challenge of the page's server, as the page gave it.
    pub challenge: Vec<u8>,
    /// The instance had a press within the window when it asked: the
    /// client may ask the user something to answer this (SPEC-G.2.5; a
    /// client that runs the page in a process of its own tests the press
    /// itself and does not take this for it).
    pub pressed: bool,
}

/// Which of Brev's imports a [`MsgRequest`] came from (SPEC appendix J
/// and K), numbered as [`MsgKind::code`] says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgKind {
    /// `msg_device` (SPEC-J.2.2): the action and the relay's challenge.
    Device,
    /// `msg_seal` (SPEC-J.2.3): the recipient and the text.
    Seal,
    /// `msg_open` (SPEC-J.2.4): an envelope.
    Open,
    /// `msg_hold` (SPEC-K.2.3): an envelope, answered with a handle for
    /// its text and never the text.
    Hold,
    /// `msg_measure` (SPEC-K.2.4): the letter's handle (four bytes), the
    /// width rounded down to 64 (four bytes) and the look (one byte). The
    /// answer is the height × 100 and the width, four bytes each.
    Measure,
    /// `msg_talk` (SPEC-K.2.7): a recipient as `msg_seal` takes it.
    Talk,
    /// `msg_forward` (SPEC-K.2.10): the letter's and the talk's handles,
    /// four bytes each.
    Forward,
    /// `msg_copy` (SPEC-K.2.11): the letter's handle. Not a request: its
    /// id is 0 and it has no answer; the client puts the text in the
    /// system's clipboard.
    Copy,
    /// `msg_drop` (SPEC-K.2.12): the handle. Not a request either: the
    /// client forgets the text or the draft.
    Drop,
}

impl MsgKind {
    /// Every kind, in the order of [`MsgKind::code`].
    pub const ALL: [MsgKind; 9] = [
        MsgKind::Device,
        MsgKind::Seal,
        MsgKind::Open,
        MsgKind::Hold,
        MsgKind::Measure,
        MsgKind::Talk,
        MsgKind::Forward,
        MsgKind::Copy,
        MsgKind::Drop,
    ];

    /// The kind as a byte, 1 to 9, for a client that sends it between
    /// processes.
    pub fn code(self) -> u8 {
        Self::ALL.iter().position(|k| *k == self).unwrap_or(0) as u8 + 1
    }

    /// The kind of a byte [`MsgKind::code`] gave.
    pub fn from_code(code: u8) -> Option<MsgKind> {
        Self::ALL.get(usize::from(code).checked_sub(1)?).copied()
    }
}

/// A request of Brev's that the page got an id for, for the client to
/// answer: [`crate::Runtime::take_msg_requests`] hands them over, and
/// [`crate::Runtime::msg_done`] takes the answer. The runtime has no key
/// and seals and opens nothing (SPEC-J.2.7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MsgRequest {
    /// The request's id, `a` of its `MSG_DONE`.
    pub id: i32,
    /// Which import.
    pub kind: MsgKind,
    /// The bytes the page gave, as it gave them.
    pub bytes: Vec<u8>,
    /// The instance had an unused press within the window when it asked:
    /// the client may ask the user something to answer this (a client
    /// that runs the page in a process of its own tests the press itself
    /// and does not take this for it, SPEC-J.2.7).
    pub pressed: bool,
}

/// Whether `bytes` are what `msg_seal` reads (SPEC-J.2.3): a recipient
/// (a bundle with its length in two bytes, or a session's id) and a text
/// with its length in four bytes, and nothing more.
pub(crate) fn seal_form(bytes: &[u8]) -> bool {
    let Some(rest) = recipient_rest(bytes) else {
        return false;
    };
    // The letter's art (beslut 23), then the text's length and the text.
    let (Some(&art), Some(len)) = (rest.first(), rest.get(1..5)) else {
        return false;
    };
    let len = u32::from_le_bytes([len[0], len[1], len[2], len[3]]) as usize;
    matches!(art, vy_abi::msg::ART_TEXT | vy_abi::msg::ART_DATA)
        && len <= vy_abi::msg::MAX_TEXT as usize
        && rest.len() == 5 + len
}

/// What follows the recipient at the start of `bytes`, as `msg_seal` and
/// `msg_talk` read it (SPEC-J.2.3, SPEC-K.2.7): a byte 1 and a bundle with
/// its length in two bytes, or a byte 2 and a session's id.
pub(crate) fn recipient_rest(bytes: &[u8]) -> Option<&[u8]> {
    Some(match bytes.first() {
        Some(&b) if b == vy_abi::msg::TO_BUNDLE => {
            let len = bytes.get(1..3)?;
            let len = usize::from(u16::from_le_bytes([len[0], len[1]]));
            bytes.get(3 + len..).filter(|_| len > 0)?
        }
        Some(&b) if b == vy_abi::msg::TO_SESSION => bytes.get(1 + vy_abi::msg::ID_LEN..)?,
        _ => return None,
    })
}

/// Something a page asked of sound (SPEC appendix F), for the client to
/// do: [`crate::Runtime::take_sounds`] hands them over in the order the
/// page asked. The runtime has held the page to SPEC-F.2.2 to SPEC-F.2.5
/// already; what is heard of it is the client's (SPEC-F.2.6 to
/// SPEC-F.2.8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sound {
    /// `snd_sample` made sound `id`: `bytes` as it read them, to be
    /// played at `rate` samples a second.
    Sample {
        /// The sound's id.
        id: u32,
        /// Samples a second.
        rate: u32,
        /// One channel, 16 bits signed, little-endian.
        bytes: Vec<u8>,
    },
    /// `snd_drop` let go of sound `id`.
    Drop {
        /// The sound's id.
        id: u32,
    },
    /// `snd_open` made sound `id` of a file in the package, whose form
    /// (SPEC-M.2.3) the runtime has tried: its bytes are the client's own,
    /// which has the package ([`crate::Runtime::file`]).
    Open {
        /// The sound's id.
        id: u32,
        /// The resource the file is.
        resource: u32,
    },
    /// `snd_scene`: the page's sound list is this from now
    /// (SPEC-M.3.1), read and tried as [`vy_abi::scene::Scene`] does.
    Scene {
        /// Its bytes as the page wrote them.
        bytes: Vec<u8>,
    },
    /// `snd_play`: sound `id` once from its start.
    Play {
        /// The sound's id.
        id: u32,
        /// Strength to the left, in thousandths.
        left: i32,
        /// Strength to the right, in thousandths.
        right: i32,
        /// Pitch, in thousandths of the sound's own.
        pitch: i32,
    },
}

/// The sounds of an instance (SPEC-F.2.2 to SPEC-F.2.5).
#[derive(Debug, Default)]
pub(crate) struct Sounds {
    /// The living sounds.
    live: std::collections::BTreeMap<u32, Living>,
    bytes: usize,
    /// The last id given; an id is never given twice.
    last: u32,
    /// Plays answered with 0 since the page's last frame began.
    pub(crate) plays: i32,
    /// Lists answered with 0 since then (SPEC-M.3.2).
    pub(crate) scenes: i32,
    /// The list that holds now, as the client has it or will.
    scene: Vec<u8>,
    /// The user has pressed a button or a key in the page since it was
    /// loaded (SPEC-F.2.5).
    pub(crate) pressed: bool,
    /// What the client has not taken yet, in order. A place is empty
    /// where something was taken back: a sound made and dropped before
    /// the client took it, with what was played of it. What is kept of
    /// sounds is so never more than the living ones, and the quotas of
    /// SPEC-F.2.2 hold for it.
    asked: Vec<Option<Sound>>,
    /// The sounds in `asked` that the client has not been handed: where
    /// each one is, and where its plays are. A drop finds them here and
    /// goes through nothing else, so that it costs the same however
    /// much is kept (SPEC-9.3.5: a drop is charged as a call).
    unsent: std::collections::BTreeMap<u32, Unsent>,
    /// How many places of `asked` are empty, and how many hold a play.
    empty: usize,
    kept_plays: usize,
    /// Where in `asked` the lists are.
    unsent_scenes: std::collections::VecDeque<usize>,
    /// For a test: how many places of the queue the drops have gone
    /// through, closing up included.
    #[cfg(test)]
    pub(crate) gone_through: u64,
}

/// A living sound: what it counts for of SPEC-F.2.2's bytes, and what a
/// voice of it is tried against. A sound of `snd_open` counts for none.
#[derive(Clone, Copy, Debug)]
struct Living {
    bytes: usize,
    samples: u32,
    channels: u8,
    opened: bool,
}

/// Where a sound the client has not taken is in the queue, and where
/// the plays of it are.
#[derive(Debug, Default)]
struct Unsent {
    at: usize,
    plays: Vec<usize>,
}

/// A host that never takes what a page asks of sound is kept no more
/// plays for than this; the sounds themselves and what is dropped of
/// them are always kept, since a host that takes later must be handed
/// every sound that lives (SPEC-F.2.7: a host that never takes plays
/// nothing anyway).
const MAX_ASKED: usize = 4_096;
/// Nor is it kept more lists for than this: as many as a page gets in two
/// frames. A host that takes after every call never has more than a
/// frame's, and is handed each of them, since a voice that is gone from
/// one list begins anew with the next (SPEC-M.3.3).
const MAX_UNSENT_SCENES: usize = 16;
/// The queue is closed up when more of it than this is empty places,
/// and they are more than half of it.
const MAX_EMPTY: usize = 64;

impl Sounds {
    /// Whether a sound of `len` bytes can be made now: `E_QUOTA` when
    /// the instance has its 256 living sounds, when their bytes would
    /// pass 16 MiB, or when it has been given the last id there is
    /// (SPEC-F.2.2). Nothing is read or kept.
    fn room(&self, len: usize) -> Result<(), i32> {
        if self.live.len() >= snd::MAX_SOUNDS as usize
            || self.bytes + len > snd::MAX_TOTAL_BYTES as usize
            || self.last >= i32::MAX as u32
        {
            return Err(err::E_QUOTA);
        }
        Ok(())
    }

    /// A new living sound of `bytes`, at `rate`, that [`Sounds::room`]
    /// has let through: its id.
    fn add(&mut self, rate: u32, bytes: &[u8]) -> u32 {
        let living = Living {
            bytes: bytes.len(),
            samples: (bytes.len() / 2) as u32,
            channels: 1,
            opened: false,
        };
        self.new_sound(living, |id| Sound::Sample {
            id,
            rate,
            bytes: bytes.to_vec(),
        })
    }

    /// A new living sound of the file `resource`, whose form is `shape`,
    /// that [`Sounds::room`] has let through: its id.
    fn open(&mut self, resource: u32, shape: vy_abi::scene::Shape) -> u32 {
        let living = Living {
            bytes: 0,
            samples: shape.samples,
            channels: shape.channels,
            opened: true,
        };
        self.new_sound(living, |id| Sound::Open { id, resource })
    }

    fn new_sound(&mut self, living: Living, asked: impl FnOnce(u32) -> Sound) -> u32 {
        self.last += 1;
        let id = self.last;
        self.live.insert(id, living);
        self.bytes += living.bytes;
        self.unsent.insert(
            id,
            Unsent {
                at: self.asked.len(),
                plays: Vec::new(),
            },
        );
        self.asked.push(Some(asked(id)));
        id
    }

    /// The list `bytes`, which the import has let through, holds from now
    /// and is kept for the host, unless it is the one that holds already.
    fn set_scene(&mut self, bytes: &[u8]) {
        if self.scene == bytes {
            return;
        }
        self.scene.clear();
        self.scene.extend_from_slice(bytes);
        if self.unsent_scenes.len() >= MAX_UNSENT_SCENES {
            if let Some(at) = self.unsent_scenes.pop_front() {
                self.asked[at] = None;
                self.empty += 1;
                if self.empty > MAX_EMPTY && self.empty * 2 > self.asked.len() {
                    self.close_up(true);
                }
            }
        }
        self.unsent_scenes.push_back(self.asked.len());
        self.asked.push(Some(Sound::Scene {
            bytes: bytes.to_vec(),
        }));
    }

    /// A play of the living sound `id` that the import has let through,
    /// kept for the host. A host that has not taken for a long time is
    /// one that never does: the plays kept for it are let go, and
    /// nothing else.
    pub(crate) fn play(&mut self, id: u32, left: i32, right: i32, pitch: i32) {
        if self.kept_plays >= MAX_ASKED {
            self.close_up(false);
        }
        if let Some(sound) = self.unsent.get_mut(&id) {
            sound.plays.push(self.asked.len());
        }
        self.kept_plays += 1;
        self.asked.push(Some(Sound::Play {
            id,
            left,
            right,
            pitch,
        }));
    }

    /// Everything kept for the host, in order.
    pub(crate) fn take(&mut self) -> Vec<Sound> {
        self.unsent.clear();
        self.empty = 0;
        self.kept_plays = 0;
        self.unsent_scenes.clear();
        std::mem::take(&mut self.asked)
            .into_iter()
            .flatten()
            .collect()
    }

    /// Let go of sound `id`; false when it is not living. A sound the
    /// host has not taken yet is taken back, with its plays: the host is
    /// never handed it, and has nothing to drop.
    fn drop_sound(&mut self, id: u32) -> bool {
        let Some(living) = self.live.remove(&id) else {
            return false;
        };
        self.bytes -= living.bytes;
        match self.unsent.remove(&id) {
            Some(sound) => {
                #[cfg(test)]
                {
                    self.gone_through += 1 + sound.plays.len() as u64;
                }
                self.asked[sound.at] = None;
                for at in &sound.plays {
                    self.asked[*at] = None;
                }
                self.empty += 1 + sound.plays.len();
                self.kept_plays -= sound.plays.len();
                if self.empty > MAX_EMPTY && self.empty * 2 > self.asked.len() {
                    self.close_up(true);
                }
            }
            None => self.asked.push(Some(Sound::Drop { id })),
        }
        true
    }

    /// Close the queue up over its empty places, with its plays or
    /// without them, and note anew where the sounds in it are. It goes
    /// through the whole queue, and is done only when half of it is
    /// empty or 4 096 plays are let go, so each thing kept is gone
    /// through a few times at most.
    fn close_up(&mut self, plays: bool) {
        #[cfg(test)]
        {
            self.gone_through += self.asked.len() as u64;
        }
        self.asked
            .retain(|s| matches!(s, Some(s) if plays || !matches!(s, Sound::Play { .. })));
        self.empty = 0;
        self.kept_plays = 0;
        self.unsent_scenes.clear();
        for sound in self.unsent.values_mut() {
            sound.plays.clear();
        }
        for (at, s) in self.asked.iter().enumerate() {
            match s {
                Some(Sound::Sample { id, .. } | Sound::Open { id, .. }) => {
                    if let Some(sound) = self.unsent.get_mut(id) {
                        sound.at = at;
                    }
                }
                Some(Sound::Scene { .. }) => self.unsent_scenes.push_back(at),
                Some(Sound::Play { id, .. }) => {
                    self.kept_plays += 1;
                    if let Some(sound) = self.unsent.get_mut(id) {
                        sound.plays.push(at);
                    }
                }
                _ => {}
            }
        }
    }

    /// Whether `snd_play` may play `id`: a living sound that `snd_sample`
    /// made (SPEC-F.2.4, SPEC-M.2.1).
    fn plays_id(&self, id: i32) -> bool {
        u32::try_from(id).is_ok_and(|id| self.live.get(&id).is_some_and(|s| !s.opened))
    }

    /// For a test (granskning 0051): as if `given` sounds had been made
    /// already, so that the last ids can be reached.
    #[cfg(all(test, feature = "wasmtime"))]
    pub(crate) fn set_given(&mut self, given: u32) {
        self.last = given;
    }
}

/// UTF-8 string in module memory, capped like [`slice`]; invalid UTF-8 is `E_ARG`.
fn string(
    host: &mut Host,
    mem: &dyn PageMemory,
    ptr: i32,
    len: i32,
    what: &'static str,
    cap: u32,
) -> Result<String, Fault> {
    let bytes = slice(host, mem, ptr, len, what, cap)?;
    std::str::from_utf8(&bytes)
        .map(str::to_owned)
        .map_err(|_| Fault::Code(err::E_ARG))
}

fn style_u16(style_id: i32) -> Result<u16, Fault> {
    u16::try_from(style_id).map_err(|_| Fault::Code(err::E_STYLE))
}

// lifecycle (SPEC-5.2.1)

pub(crate) fn abi_version() -> i32 {
    ABI_VERSION
}

pub(crate) fn log(host: &mut Host, mem: &mut dyn PageMemory, lvl: i32, ptr: i32, len: i32) -> i32 {
    match slice(host, mem, ptr, len, "message", limits::MAX_LOG_BYTES) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            host.charge(text.len());
            if !host.is_mark(level::clamp(lvl), &text) {
                // A level outside 0..=3 is recorded as error; the
                // call itself never fails on its level (SPEC-5.2.1).
                host.log(LogSource::Module, level::clamp(lvl), text);
            }
            err::OK
        }
        Err(fault) => host.refuse("log", &fault),
    }
}

pub(crate) fn request_frame(host: &mut Host) {
    host.wants_frame = true;
}

pub(crate) fn exit(host: &mut Host, code: i32) {
    host.exited = Some(code);
}

// display list (SPEC-5.2.3): every call is charged the bytes it encoded.

pub(crate) fn dl_begin(host: &mut Host) -> i32 {
    // A new list also starts a new link set (SPEC-5.2.10).
    match host.dl.begin() {
        Ok(()) => {
            host.links.clear();
            err::OK
        }
        Err(code) => host.refuse("dl_begin", &code.into()),
    }
}

pub(crate) fn dl_end(host: &mut Host) -> i32 {
    let before = host.dl.bytes().len();
    let code = match host.dl.end() {
        Ok(()) => err::OK,
        Err(code) => host.refuse("dl_end", &code.into()),
    };
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    code
}

pub(crate) fn dl_rect(
    host: &mut Host,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    color: i32,
) -> i32 {
    let before = host.dl.bytes().len();
    let code = match host.dl.rect(x, y, w, h, radius, color as u32) {
        Ok(()) => err::OK,
        Err(code) => host.refuse("dl_rect", &code.into()),
    };
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    code
}

pub(crate) fn dl_text(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    x: f32,
    y: f32,
    w: f32,
    style_id: i32,
    ptr: i32,
    len: i32,
) -> i64 {
    let before = host.dl.bytes().len();
    let result = (|| {
        // Everything that can refuse the call is checked before
        // the text is copied or shaped.
        if !host.dl.is_open() {
            return Err(Fault::Code(err::E_DL_STATE));
        }
        if host.dl.op_count() >= limits::MAX_OPS_PER_FRAME {
            return Err(Fault::Code(err::E_DL_FULL));
        }
        let sid = style_u16(style_id)?;
        if host.text.get_style(sid).is_none() {
            return Err(Fault::Code(err::E_STYLE));
        }
        let text = string(host, mem, ptr, len, "text", limits::MAX_TEXT_BYTES)?;
        host.frame_text_room(text.len())?;
        host.charge(text.len());
        let size = host.text.measure(sid, w, &text)?;
        host.dl.text(x, y, w, sid, text.as_bytes())?;
        // Width and height packed like `text_measure` (SPEC-5.2.4, SPEC-5.2.5).
        Ok(pack_x100(size.w, size.h))
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(packed) => packed,
        Err(fault) => i64::from(host.refuse("dl_text", &fault)),
    }
}

pub(crate) fn dl_image(
    host: &mut Host,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    resource_id: i32,
    fit_mode: i32,
) -> i32 {
    let before = host.dl.bytes().len();
    let result = (|| {
        if !host.dl.is_open() {
            return Err(Fault::Code(err::E_DL_STATE));
        }
        if host.dl.op_count() >= limits::MAX_OPS_PER_FRAME {
            return Err(Fault::Code(err::E_DL_FULL));
        }
        let fit_mode = match fit_mode {
            fit::COVER => vy_dl::Fit::Cover,
            fit::CONTAIN => vy_dl::Fit::Contain,
            fit::STRETCH => vy_dl::Fit::Stretch,
            _ => return Err(Fault::Code(err::E_ARG)),
        };
        // Index 0 is the module itself (SPEC-4.5.1); ids are u16 on the wire.
        let id = match u16::try_from(resource_id) {
            Ok(id) if id > 0 && usize::from(id) <= host.images.resource_count() => id,
            _ => return Err(Fault::Code(err::E_RESOURCE)),
        };
        // Decoded at first use (SPEC-6.5.1), and again when it has
        // been let go (SPEC-9.3.11). The cost is bounded by the signed
        // manifest and by the cache's own pace, not by what the module
        // does per frame, so it is not charged to the frame budget
        // (SPEC-5.3.3); M3 decodes off the UI thread.
        host.images.ensure(id);
        if let Err(e) = host.images.get(id) {
            host.host_log(format!("dl_image: resource {id}: {e}"));
            return Err(Fault::Code(e.code()));
        }
        host.dl.image(x, y, w, h, id, fit_mode)?;
        Ok(())
    })();
    let code = match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_image", &fault),
    };
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    code
}

/// Resource `resource_id` as an image with the rectangle `(sx, sy, sw, sh)`
/// within it, for `dl_sprite` (SPEC-D.2.2) and `dl_picture` (SPEC-L.34.2):
/// `E_RESOURCE` for what is no image, then `E_ARG` for a rectangle that is
/// not.
fn part_of_image(
    host: &mut Host,
    call: &str,
    resource_id: i32,
    rect: [i32; 4],
) -> Result<(u16, [u16; 4]), Fault> {
    // As `dl_image`: index 0 is the module itself
    // (SPEC-4.5.1), and the image is decoded at its first
    // use, outside the frame budget (SPEC-6.5.1).
    let id = match u16::try_from(resource_id) {
        Ok(id) if id > 0 && usize::from(id) <= host.images.resource_count() => id,
        _ => return Err(Fault::Code(err::E_RESOURCE)),
    };
    host.images.ensure(id);
    let (iw, ih) = match host.images.get(id) {
        Ok(img) => (i64::from(img.width), i64::from(img.height)),
        Err(e) => {
            host.host_log(format!("{call}: resource {id}: {e}"));
            return Err(Fault::Code(e.code()));
        }
    };
    // In 64 bits no sum of two `i32` wraps. A rectangle
    // within the image fits `u16`: no side is over 8192.
    let [sx, sy, sw, sh] = rect.map(i64::from);
    if sx >= 0 && sy >= 0 && sw >= 1 && sh >= 1 && sx + sw <= iw && sy + sh <= ih {
        Ok((id, rect.map(|v| v as u16)))
    } else {
        Err(Fault::Code(err::E_ARG))
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn dl_sprite(
    host: &mut Host,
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
    let before = host.dl.bytes().len();
    let result = (|| {
        // Tried in the order SPEC-D.2.2 gives, so that a page
        // sees the same code from every client.
        if !host.dl.is_open() {
            return Err(Fault::Code(err::E_DL_STATE));
        }
        // No room for the op: too many ops (SPEC-6.1.6) or too
        // many bytes (SPEC-9.3.2), before the resource is
        // looked at (granskning 0031, uppföljning).
        if !host.dl.has_room(vy_dl::SPRITE_BYTES) {
            return Err(Fault::Code(err::E_DL_FULL));
        }
        let (id, src) = part_of_image(host, "dl_sprite", resource_id, [sx, sy, sw, sh])?;
        if flags & !sprite::KNOWN != 0 {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.sprite(x, y, w, h, id, src, flags as u8)?;
        Ok(())
    })();
    let code = match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_sprite", &fault),
    };
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    code
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn dl_picture(
    host: &mut Host,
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
    let before = host.dl.bytes().len();
    // Tried in the order SPEC-L.34.2 gives.
    let result = (|| {
        if !host.dl.is_open() {
            return Err(Fault::Code(err::E_DL_STATE));
        }
        if !host.dl.has_room(vy_dl::PICTURE_BYTES) {
            return Err(Fault::Code(err::E_DL_FULL));
        }
        let (id, src) = part_of_image(host, "dl_picture", resource_id, [sx, sy, sw, sh])?;
        host.dl.picture(x, y, w, h, id, src, tint as u32)?;
        Ok(())
    })();
    let code = match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_picture", &fault),
    };
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    code
}

// The 3D layer (SPEC appendix D.4–D.7).

pub(crate) fn m3_model(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32, len: i32) -> i32 {
    // Tried in the order SPEC-D.5.1 gives: the length before
    // any copy, then the bytes, then the quota.
    let result = (|| {
        // Too short is told by the length: nothing is read for it.
        span(mem, ptr, len, "model", m3::MAX_MODEL_BYTES)?;
        if len < m3::MODEL_HEADER_BYTES as i32 {
            return Err(Fault::Code(err::E_ARG));
        }
        let bytes = slice(host, mem, ptr, len, "model", m3::MAX_MODEL_BYTES)?;
        host.owe((bytes.len() as u64).saturating_mul(FUEL_PER_MODEL_BYTE));
        let model = vy_render::Model::parse(&bytes)?;
        Ok(host.images.models.add(model)?)
    })();
    match result {
        Ok(id) => id as i32,
        Err(fault) => host.refuse("m3_model", &fault),
    }
}

pub(crate) fn m3_drop(host: &mut Host, model: i32) -> i32 {
    let living = u32::try_from(model).is_ok_and(|id| host.images.models.drop_model(id));
    if living {
        err::OK
    } else {
        host.refuse("m3_drop", &Fault::Code(err::E_ARG))
    }
}

pub(crate) fn dl_scene(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    // SPEC-D.5.3: the list's state and room, then the bytes and
    // their values.
    let result = (|| {
        host.dl.may_scene()?;
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::SCENE_ARG_BYTES as i32,
            "scene",
            m3::SCENE_ARG_BYTES,
        )?;
        let values: [f32; vy_dl::SCENE_VALUES] = core::array::from_fn(|i| {
            f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap())
        });
        let scene = vy_dl::Scene::from_values(&values);
        if !scene.is_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.scene(&scene)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_scene", &fault),
    }
}

pub(crate) fn dl_mesh(host: &mut Host, mem: &mut dyn PageMemory, model: i32, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    let mut triangles = 0;
    // Tried in the order SPEC-D.5.4 gives.
    let result = (|| {
        let living = u32::try_from(model)
            .ok()
            .and_then(|id| host.images.models.get(id));
        triangles = living.map_or(0, |m| m.triangles());
        let vertices = living.map_or(0, |m| m.positions.len() as u64);
        let alive = living.is_some();
        host.dl.may_mesh(triangles, vertices)?;
        // One error for both (SPEC-D.5.4): the bytes outside memory or the
        // model not living, told before the bytes are read.
        span(
            mem,
            ptr,
            m3::MESH_ARG_BYTES as i32,
            "mesh",
            m3::MESH_ARG_BYTES,
        )?;
        if !alive {
            return Err(Fault::Code(err::E_ARG));
        }
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::MESH_ARG_BYTES as i32,
            "mesh",
            m3::MESH_ARG_BYTES,
        )?;
        let f = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let word = |i: usize| i32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let (image, flags) = (word(12), word(17));
        let image = match image {
            0 => 0,
            id => {
                // As `dl_image` (SPEC-6.5.1): decoded at first
                // use, outside the frame budget.
                let id = match u16::try_from(id) {
                    Ok(id) if usize::from(id) <= host.images.resource_count() => id,
                    _ => return Err(Fault::Code(err::E_RESOURCE)),
                };
                host.images.ensure(id);
                let side = match host.images.get(id) {
                    Ok(img) => (img.width == img.height).then_some(img.width),
                    Err(e) => {
                        host.host_log(format!("dl_mesh: resource {id}: {e}"));
                        return Err(Fault::Code(e.code()));
                    }
                };
                if !side.is_some_and(|s| s.is_power_of_two() && s <= m3::MAX_IMAGE_SIDE) {
                    return Err(Fault::Code(err::E_ARG));
                }
                id
            }
        };
        let mesh = vy_dl::Mesh {
            model: model as u32,
            matrix: core::array::from_fn(f),
            image,
            tint: [f(13), f(14), f(15)],
            gloss: f(16),
            flags: u8::try_from(flags).unwrap_or(u8::MAX),
        };
        if !(0..=m3::KNOWN).contains(&flags) || !mesh.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.mesh(&mesh, triangles, vertices)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => {
            host.owe(triangles.saturating_mul(FUEL_PER_TRIANGLE));
            err::OK
        }
        Err(fault) => host.refuse("dl_mesh", &fault),
    }
}

// Skin and joints (SPEC appendix L).

pub(crate) fn m3_skin(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32, len: i32) -> i32 {
    // Tried in the order SPEC-L.2.1 gives, which is m3_model's: the length
    // before any copy, then the bytes, then the quota.
    let result = (|| {
        span(mem, ptr, len, "skin", m3::MAX_SKIN_BYTES)?;
        if len < m3::SKIN_HEADER_BYTES as i32 {
            return Err(Fault::Code(err::E_ARG));
        }
        let bytes = slice(host, mem, ptr, len, "skin", m3::MAX_SKIN_BYTES)?;
        host.owe((bytes.len() as u64).saturating_mul(FUEL_PER_MODEL_BYTE));
        let model = vy_render::Model::parse_skin(&bytes)?;
        Ok(host.images.models.add(model)?)
    })();
    match result {
        Ok(id) => id as i32,
        Err(fault) => host.refuse("m3_skin", &fault),
    }
}

pub(crate) fn dl_bend(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    model: i32,
    ptr: i32,
    joints: i32,
) -> i32 {
    let before = host.dl.bytes().len();
    let mut triangles = 0;
    // Tried in the order SPEC-L.2.2 gives: the list's state, the number of
    // joints, the room; then what the ids and lengths alone refuse, before
    // the bytes are read (SPEC-9.3.8); then the image and the values.
    let result = (|| {
        let living = u32::try_from(model)
            .ok()
            .and_then(|id| host.images.models.get(id));
        triangles = living.map_or(0, |m| m.triangles());
        let vertices = living.map_or(0, |m| m.positions.len() as u64);
        let skin_joints = living.and_then(|m| m.skin.as_ref()).map(|s| s.joints);
        let wanted = u32::try_from(joints).unwrap_or(0);
        host.dl.may_bend(wanted, triangles, vertices)?;
        let len = m3::bend_arg_bytes(wanted);
        span(mem, ptr, len as i32, "bend", len)?;
        if skin_joints != Some(wanted) {
            return Err(Fault::Code(err::E_ARG));
        }
        let bytes = slice(host, mem, ptr, len as i32, "bend", len)?;
        let f = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let word = |i: usize| i32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let (image, flags) = (word(12), word(17));
        let image = match image {
            0 => 0,
            id => {
                // As `dl_image` (SPEC-6.5.1): decoded at first
                // use, outside the frame budget.
                let id = match u16::try_from(id) {
                    Ok(id) if usize::from(id) <= host.images.resource_count() => id,
                    _ => return Err(Fault::Code(err::E_RESOURCE)),
                };
                host.images.ensure(id);
                let side = match host.images.get(id) {
                    Ok(img) => (img.width == img.height).then_some(img.width),
                    Err(e) => {
                        host.host_log(format!("dl_bend: resource {id}: {e}"));
                        return Err(Fault::Code(e.code()));
                    }
                };
                if !side.is_some_and(|s| s.is_power_of_two() && s <= m3::MAX_IMAGE_SIDE) {
                    return Err(Fault::Code(err::E_ARG));
                }
                id
            }
        };
        let bend = vy_dl::Bend {
            mesh: vy_dl::Mesh {
                model: model as u32,
                matrix: core::array::from_fn(f),
                image,
                tint: [f(13), f(14), f(15)],
                gloss: f(16),
                flags: u8::try_from(flags).unwrap_or(u8::MAX),
            },
            joints: (0..wanted as usize)
                .map(|j| core::array::from_fn(|i| f(18 + 12 * j + i)))
                .collect(),
        };
        if !(0..=m3::KNOWN).contains(&flags) || !bend.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.bend(&bend, triangles, vertices)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => {
            host.owe(triangles.saturating_mul(FUEL_PER_TRIANGLE));
            err::OK
        }
        Err(fault) => host.refuse("dl_bend", &fault),
    }
}

pub(crate) fn dl_many(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    model: i32,
    ptr: i32,
    count: i32,
) -> i32 {
    let before = host.dl.bytes().len();
    let mut drawn = 0u64;
    // Tried in the order SPEC-L.16.2 gives: the list's state, the count,
    // the room; then the bytes or the model not living, before the bytes
    // are read (SPEC-9.3.8); then the image and the values.
    let result = (|| {
        let living = u32::try_from(model)
            .ok()
            .and_then(|id| host.images.models.get(id));
        let triangles = living.map_or(0, |m| m.triangles());
        let vertices = living.map_or(0, |m| m.positions.len() as u64);
        let alive = living.is_some();
        let wanted = u32::try_from(count).unwrap_or(0);
        host.dl.may_many(wanted, triangles, vertices)?;
        let len = m3::many_arg_bytes(wanted);
        span(mem, ptr, len as i32, "many", len)?;
        if !alive {
            return Err(Fault::Code(err::E_ARG));
        }
        let bytes = slice(host, mem, ptr, len as i32, "many", len)?;
        let f = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let word = |i: usize| i32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let (image, flags) = (word(0), word(2));
        let image = match image {
            0 => 0,
            id => {
                // As `dl_image` (SPEC-6.5.1): decoded at first
                // use, outside the frame budget.
                let id = match u16::try_from(id) {
                    Ok(id) if usize::from(id) <= host.images.resource_count() => id,
                    _ => return Err(Fault::Code(err::E_RESOURCE)),
                };
                host.images.ensure(id);
                let side = match host.images.get(id) {
                    Ok(img) => (img.width == img.height).then_some(img.width),
                    Err(e) => {
                        host.host_log(format!("dl_many: resource {id}: {e}"));
                        return Err(Fault::Code(e.code()));
                    }
                };
                if !side.is_some_and(|s| s.is_power_of_two() && s <= m3::MAX_IMAGE_SIDE) {
                    return Err(Fault::Code(err::E_ARG));
                }
                id
            }
        };
        let many = vy_dl::Many {
            model: model as u32,
            image,
            gloss: f(1),
            flags: u8::try_from(flags).unwrap_or(u8::MAX),
            instances: (0..wanted as usize)
                .map(|k| {
                    let at = 3 + 15 * k;
                    (
                        core::array::from_fn(|i| f(at + i)),
                        [f(at + 12), f(at + 13), f(at + 14)],
                    )
                })
                .collect(),
        };
        if !(0..=m3::MANY_KNOWN).contains(&flags) || !many.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.many(&many, triangles, vertices)?;
        drawn = triangles.saturating_mul(u64::from(wanted));
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => {
            host.owe(drawn.saturating_mul(FUEL_PER_TRIANGLE));
            err::OK
        }
        Err(fault) => host.refuse("dl_many", &fault),
    }
}

// Sparks and trails (SPEC appendix L.4).

/// The image a `SPARKS` or `TRAIL` names, as `dl_glass` tries it: 0 for
/// none, `E_RESOURCE` when it is not an image of the package that decodes
/// (as for `dl_image`, SPEC-6.5.1), and `E_ARG` when it is not square with
/// a side a power of two of at most 1024 (SPEC-L.4.1, SPEC-L.4.2).
fn layer_image(host: &mut Host, image: i32, name: &str) -> Result<u16, Fault> {
    if image == 0 {
        return Ok(0);
    }
    // Decoded at first use, outside the frame budget.
    let id = match u16::try_from(image) {
        Ok(id) if usize::from(id) <= host.images.resource_count() => id,
        _ => return Err(Fault::Code(err::E_RESOURCE)),
    };
    host.images.ensure(id);
    let side = match host.images.get(id) {
        Ok(img) => (img.width == img.height).then_some(img.width),
        Err(e) => {
            host.host_log(format!("{name}: resource {id}: {e}"));
            return Err(Fault::Code(e.code()));
        }
    };
    if !side.is_some_and(|s| s.is_power_of_two() && s <= m3::MAX_IMAGE_SIDE) {
        return Err(Fault::Code(err::E_ARG));
    }
    Ok(id)
}

/// The flags of a `SPARKS` or `TRAIL` as `dl_sparks` and `dl_trail` read
/// them: `E_ARG` for a bit but `ADDITIVE` (SPEC-L.4.1, SPEC-L.4.2).
fn sparks_flags(flags: i32) -> Result<u8, Fault> {
    if flags & !m3::SPARKS_KNOWN != 0 {
        return Err(Fault::Code(err::E_ARG));
    }
    Ok(flags as u8)
}

pub(crate) fn dl_sparks(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32, count: i32) -> i32 {
    let before = host.dl.bytes().len();
    let mut triangles = 0;
    // Tried in the order SPEC-L.4.1 gives: the list's state, the count,
    // the room; then the bytes, read only when the count and the room
    // allow them (SPEC-9.3.8); then the image and the values.
    let result = (|| {
        let wanted = u32::try_from(count).unwrap_or(0);
        host.dl.may_sparks(wanted)?;
        let len = m3::sparks_arg_bytes(wanted);
        span(mem, ptr, len as i32, "sparks", len)?;
        let bytes = slice(host, mem, ptr, len as i32, "sparks", len)?;
        let f = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let word = |at: usize| i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let image = layer_image(host, word(0), "dl_sparks")?;
        let cells = u8::try_from(word(16)).unwrap_or(0);
        let flags = sparks_flags(word(20))?;
        let head = m3::SPARKS_HEADER_BYTES as usize;
        let sparks = vy_dl::Sparks {
            image,
            tint: [f(4), f(8), f(12)],
            cells,
            flags,
            sparks: bytes[head..]
                .chunks_exact(m3::SPARK_BYTES as usize)
                .map(|b| {
                    let f = |at: usize| f32::from_le_bytes(b[at..at + 4].try_into().unwrap());
                    vy_dl::Spark {
                        at: [f(0), f(4), f(8)],
                        size: f(12),
                        rgba: [b[16], b[17], b[18], b[19]],
                        cell: b[20],
                        zero: b[21],
                        turn: u16::from_le_bytes([b[22], b[23]]),
                    }
                })
                .collect(),
        };
        if !sparks.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.sparks(&sparks)?;
        triangles = sparks.counts().0;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => {
            host.owe(triangles.saturating_mul(FUEL_PER_TRIANGLE));
            err::OK
        }
        Err(fault) => host.refuse("dl_sparks", &fault),
    }
}

pub(crate) fn dl_trail(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32, count: i32) -> i32 {
    let before = host.dl.bytes().len();
    let mut triangles = 0;
    // Tried in the order SPEC-L.4.2 gives, as `dl_sparks`.
    let result = (|| {
        let wanted = u32::try_from(count).unwrap_or(0);
        host.dl.may_trail(wanted)?;
        let len = m3::trail_arg_bytes(wanted);
        span(mem, ptr, len as i32, "trail", len)?;
        let bytes = slice(host, mem, ptr, len as i32, "trail", len)?;
        let f = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let word = |at: usize| i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let image = layer_image(host, word(0), "dl_trail")?;
        let flags = sparks_flags(word(16))?;
        let head = m3::TRAIL_HEADER_BYTES as usize;
        let trail = vy_dl::Trail {
            image,
            tint: [f(4), f(8), f(12)],
            flags,
            points: bytes[head..]
                .chunks_exact(m3::TRAIL_POINT_BYTES as usize)
                .map(|b| {
                    let f = |at: usize| f32::from_le_bytes(b[at..at + 4].try_into().unwrap());
                    vy_dl::TrailPoint {
                        at: [f(0), f(4), f(8)],
                        width: f(12),
                        rgba: [b[16], b[17], b[18], b[19]],
                    }
                })
                .collect(),
        };
        if !trail.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.trail(&trail)?;
        triangles = trail.counts().0;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => {
            host.owe(triangles.saturating_mul(FUEL_PER_TRIANGLE));
            err::OK
        }
        Err(fault) => host.refuse("dl_trail", &fault),
    }
}

// Light, glass and the layer in linear light (SPEC appendix H).

pub(crate) fn dl_look(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    // SPEC-H.2.2: the list's state and room, then the bytes and
    // their values.
    let result = (|| {
        host.dl.may_look()?;
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::LOOK_ARG_BYTES as i32,
            "look",
            m3::LOOK_ARG_BYTES,
        )?;
        let f = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let look = vy_dl::Look {
            exposure: f(0),
            bloom: f(1),
            bloom_from: f(2),
            haze: f(3),
        };
        if !look.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.look(&look)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_look", &fault),
    }
}

pub(crate) fn dl_light(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    // SPEC-H.2.3: the list's state, room and lights, then the
    // bytes and their values.
    let result = (|| {
        host.dl.may_light()?;
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::LIGHT_ARG_BYTES as i32,
            "light",
            m3::LIGHT_ARG_BYTES,
        )?;
        let f = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let light = vy_dl::Light {
            at: [f(0), f(1), f(2)],
            color: [f(3), f(4), f(5)],
            reach: f(6),
        };
        if !light.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.light(&light)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_light", &fault),
    }
}

pub(crate) fn dl_glass(host: &mut Host, mem: &mut dyn PageMemory, model: i32, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    let mut triangles = 0;
    // Tried in the order SPEC-H.2.4 gives, which is
    // `dl_mesh`'s (SPEC-D.5.4).
    let result = (|| {
        let living = u32::try_from(model)
            .ok()
            .and_then(|id| host.images.models.get(id));
        triangles = living.map_or(0, |m| m.triangles());
        let vertices = living.map_or(0, |m| m.positions.len() as u64);
        let alive = living.is_some();
        host.dl.may_glass(triangles, vertices)?;
        // One error for both (SPEC-D.5.4): the bytes outside memory or the
        // model not living, told before the bytes are read.
        span(
            mem,
            ptr,
            m3::GLASS_ARG_BYTES as i32,
            "glass",
            m3::GLASS_ARG_BYTES,
        )?;
        if !alive {
            return Err(Fault::Code(err::E_ARG));
        }
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::GLASS_ARG_BYTES as i32,
            "glass",
            m3::GLASS_ARG_BYTES,
        )?;
        let f = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let word = |i: usize| i32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let (image, flags) = (word(12), word(18));
        let image = match image {
            0 => 0,
            id => {
                // As `dl_image` (SPEC-6.5.1): decoded at first
                // use, outside the frame budget.
                let id = match u16::try_from(id) {
                    Ok(id) if usize::from(id) <= host.images.resource_count() => id,
                    _ => return Err(Fault::Code(err::E_RESOURCE)),
                };
                host.images.ensure(id);
                let side = match host.images.get(id) {
                    Ok(img) => (img.width == img.height).then_some(img.width),
                    Err(e) => {
                        host.host_log(format!("dl_glass: resource {id}: {e}"));
                        return Err(Fault::Code(e.code()));
                    }
                };
                if !side.is_some_and(|s| s.is_power_of_two() && s <= m3::MAX_IMAGE_SIDE) {
                    return Err(Fault::Code(err::E_ARG));
                }
                id
            }
        };
        let glass = vy_dl::Glass {
            model: model as u32,
            matrix: core::array::from_fn(f),
            image,
            tint: [f(13), f(14), f(15)],
            gloss: f(16),
            opacity: f(17),
            flags: u8::try_from(flags).unwrap_or(u8::MAX),
        };
        if !(0..=m3::GLASS_KNOWN).contains(&flags) || !glass.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.glass(&glass, triangles, vertices)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => {
            host.owe(triangles.saturating_mul(FUEL_PER_TRIANGLE));
            err::OK
        }
        Err(fault) => host.refuse("dl_glass", &fault),
    }
}

// Shadow in corners, soft shadows, sharp images, the sun's shafts,
// the picture's colour and relief (SPEC appendix I).

pub(crate) fn dl_shade(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    // SPEC-I.2.2: the list's state and room, then the bytes and
    // their values.
    let result = (|| {
        host.dl.may_shade()?;
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::SHADE_ARG_BYTES as i32,
            "shade",
            m3::SHADE_ARG_BYTES,
        )?;
        let f = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let word = |i: usize| i32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let (soft, sharp) = (word(2), word(3));
        let shade = vy_dl::Shade {
            ao_radius: f(0),
            ao_strength: f(1),
            soft: u8::try_from(soft).unwrap_or(u8::MAX),
            sharp: u8::try_from(sharp).unwrap_or(0),
            shafts: f(4),
        };
        if !(0..=m3::MAX_SOFT).contains(&soft)
            || !(1..=m3::MAX_SHARP).contains(&sharp)
            || !shade.values_valid()
        {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.shade(&shade)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_shade", &fault),
    }
}

pub(crate) fn dl_grade(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    // SPEC-I.2.3: the list's state and room, then the bytes and
    // their values.
    let result = (|| {
        host.dl.may_grade()?;
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::GRADE_ARG_BYTES as i32,
            "grade",
            m3::GRADE_ARG_BYTES,
        )?;
        let f = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let grade = vy_dl::Grade {
            saturation: f(0),
            contrast: f(1),
            warmth: f(2),
            vignette: f(3),
            sharpen: f(4),
        };
        if !grade.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.grade(&grade)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_grade", &fault),
    }
}

pub(crate) fn dl_toon(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    // SPEC-L.6.2: the list's state and room, then the bytes and their
    // values.
    let result = (|| {
        host.dl.may_toon()?;
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::TOON_ARG_BYTES as i32,
            "toon",
            m3::TOON_ARG_BYTES,
        )?;
        let word = |i: usize| bytes[4 * i..4 * i + 4].try_into().unwrap();
        let f = |i: usize| f32::from_le_bytes(word(i));
        let bands = i32::from_le_bytes(word(0));
        let bands = u8::try_from(bands)
            .ok()
            .filter(|&b| i32::from(b) <= m3::MAX_BANDS)
            .ok_or(Fault::Code(err::E_ARG))?;
        let toon = vy_dl::Toon {
            bands,
            soft: f(1),
            shadow: [f(2), f(3), f(4)],
            flat: f(5),
            ink: f(6),
            ink_rgb: [f(7), f(8), f(9)],
            edge: f(10),
            crease: f(11),
        };
        if !toon.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.toon(&toon)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_toon", &fault),
    }
}

pub(crate) fn dl_focus(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    // SPEC-L.8.2: the list's state and room, then the bytes and their
    // values.
    let result = (|| {
        host.dl.may_focus()?;
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::FOCUS_ARG_BYTES as i32,
            "focus",
            m3::FOCUS_ARG_BYTES,
        )?;
        let word = |i: usize| bytes[4 * i..4 * i + 4].try_into().unwrap();
        let f = |i: usize| f32::from_le_bytes(word(i));
        let (least, most) = m3::FOCUS_SIZES;
        let size = i32::from_le_bytes(word(4));
        let size = u8::try_from(size)
            .ok()
            .filter(|&n| (least..=most).contains(&i32::from(n)))
            .ok_or(Fault::Code(err::E_ARG))?;
        let focus = vy_dl::Focus {
            distance: f(0),
            sharp: f(1),
            range: f(2),
            blur: f(3),
            size,
        };
        if !focus.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.focus(&focus)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_focus", &fault),
    }
}

pub(crate) fn dl_rim(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    // Tried in the order SPEC-L.10.2 gives: the list and its room, the
    // bytes and image 0, the image a resource of the package, then a
    // second RIM for it and the values.
    let result = (|| {
        host.dl.may_rim()?;
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::RIM_ARG_BYTES as i32,
            "rim",
            m3::RIM_ARG_BYTES,
        )?;
        let word = |i: usize| bytes[4 * i..4 * i + 4].try_into().unwrap();
        let image = i32::from_le_bytes(word(0));
        if image == 0 {
            return Err(Fault::Code(err::E_ARG));
        }
        let id = match u16::try_from(image) {
            Ok(id) if usize::from(id) <= host.images.resource_count() => id,
            _ => return Err(Fault::Code(err::E_RESOURCE)),
        };
        let rim = vy_dl::Rim {
            image: id,
            strength: f32::from_le_bytes(word(1)),
            width: f32::from_le_bytes(word(2)),
        };
        if host.dl.has_rim(id) || !rim.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.rim(&rim)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_rim", &fault),
    }
}

pub(crate) fn dl_air(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    // SPEC-L.12.2: the list's state and room, then the bytes and their
    // values.
    let result = (|| {
        host.dl.may_air()?;
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::AIR_ARG_BYTES as i32,
            "air",
            m3::AIR_ARG_BYTES,
        )?;
        let f = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let air = vy_dl::Air {
            base: f(0),
            falloff: f(1),
        };
        if !air.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.air(&air)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_air", &fault),
    }
}

pub(crate) fn dl_water(host: &mut Host, mem: &mut dyn PageMemory, model: i32, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    let mut drawn = 0u64;
    // Tried in the order SPEC-L.14.2 gives: the list, its room and the
    // model's triangles and vertices, then the bytes or the model not
    // living (one error, told before the bytes are read, as for
    // `dl_glass`), then the values.
    let result = (|| {
        let living = u32::try_from(model)
            .ok()
            .and_then(|id| host.images.models.get(id));
        let triangles = living.map_or(0, |m| m.triangles());
        let vertices = living.map_or(0, |m| m.positions.len() as u64);
        let alive = living.is_some();
        host.dl.may_water(triangles, vertices)?;
        span(
            mem,
            ptr,
            m3::WATER_ARG_BYTES as i32,
            "water",
            m3::WATER_ARG_BYTES,
        )?;
        if !alive {
            return Err(Fault::Code(err::E_ARG));
        }
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::WATER_ARG_BYTES as i32,
            "water",
            m3::WATER_ARG_BYTES,
        )?;
        let f = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let water = vy_dl::Water {
            model: model as u32,
            matrix: core::array::from_fn(f),
            colour: [f(12), f(13), f(14)],
            time: f(15),
            waves: core::array::from_fn(|w| core::array::from_fn(|i| f(16 + 4 * w + i))),
        };
        if !water.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.water(&water, triangles, vertices)?;
        drawn = triangles;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => {
            host.owe(drawn.saturating_mul(FUEL_PER_TRIANGLE));
            err::OK
        }
        Err(fault) => host.refuse("dl_water", &fault),
    }
}

pub(crate) fn dl_matter(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    // Tried in the order SPEC-L.18.2 gives: the list and its room, the
    // bytes and the ids 0, the image a resource and the map an image that
    // decodes, the map's side, a second MATTER for the image and `glow`.
    let result = (|| {
        host.dl.may_matter()?;
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::MATTER_ARG_BYTES as i32,
            "matter",
            m3::MATTER_ARG_BYTES,
        )?;
        let word = |i: usize| i32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
        let (image, map) = (word(0), word(1));
        let glow = f32::from_le_bytes(bytes[8..12].try_into().unwrap());
        if image == 0 || map == 0 {
            return Err(Fault::Code(err::E_ARG));
        }
        let resource = |id: i32| match u16::try_from(id) {
            Ok(id) if usize::from(id) <= host.images.resource_count() => Ok(id),
            _ => Err(Fault::Code(err::E_RESOURCE)),
        };
        let (image, map) = (resource(image)?, resource(map)?);
        host.images.ensure(map);
        let side = match host.images.get(map) {
            Ok(img) => (img.width == img.height).then_some(img.width),
            Err(e) => {
                host.host_log(format!("dl_matter: resource {map}: {e}"));
                return Err(Fault::Code(e.code()));
            }
        };
        let matter = vy_dl::Matter { image, map, glow };
        if !side.is_some_and(|s| s.is_power_of_two() && s <= m3::MAX_IMAGE_SIDE)
            || host.dl.has_matter(image)
            || !matter.values_valid()
        {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.matter(&matter)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_matter", &fault),
    }
}

pub(crate) fn dl_cut(host: &mut Host, image: i32, edge: f32) -> i32 {
    let before = host.dl.bytes().len();
    // Tried in the order SPEC-L.20.2 gives: the list and its room, the
    // image 0, the image a resource, then a second CUT for the image and
    // `edge`.
    let result = (|| {
        host.dl.may_cut()?;
        if image == 0 {
            return Err(Fault::Code(err::E_ARG));
        }
        let image = match u16::try_from(image) {
            Ok(id) if usize::from(id) <= host.images.resource_count() => id,
            _ => return Err(Fault::Code(err::E_RESOURCE)),
        };
        let cut = vy_dl::Cut { image, edge };
        if host.dl.has_cut(image) || !cut.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.cut(&cut)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_cut", &fault),
    }
}

pub(crate) fn dl_mirror(host: &mut Host, height: f32, ripple: f32) -> i32 {
    let before = host.dl.bytes().len();
    // Tried in the order SPEC-L.22.2 gives: the list and its room, then
    // the numbers.
    let result = host.dl.mirror(&vy_dl::Mirror { height, ripple });
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(code) => host.refuse("dl_mirror", &code.into()),
    }
}

pub(crate) fn dl_far(host: &mut Host, x: f32, y: f32, z: f32, radius: f32, reach: f32) -> i32 {
    let before = host.dl.bytes().len();
    // Tried in the order SPEC-L.24.2 gives: the list and its room, then
    // the numbers.
    let result = host.dl.far(&vy_dl::Far {
        centre: [x, y, z],
        radius,
        reach,
    });
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(code) => host.refuse("dl_far", &code.into()),
    }
}

pub(crate) fn dl_sheer(host: &mut Host, image: i32, amount: f32) -> i32 {
    let before = host.dl.bytes().len();
    // Tried in the order SPEC-L.26.2 gives: the list and its room, the
    // image 0, the image a resource, then a second SHEER for the image and
    // `amount`.
    let result = (|| {
        host.dl.may_sheer()?;
        if image == 0 {
            return Err(Fault::Code(err::E_ARG));
        }
        let image = match u16::try_from(image) {
            Ok(id) if usize::from(id) <= host.images.resource_count() => id,
            _ => return Err(Fault::Code(err::E_RESOURCE)),
        };
        let sheer = vy_dl::Sheer { image, amount };
        if host.dl.has_sheer(image) || !sheer.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.sheer(&sheer)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_sheer", &fault),
    }
}

pub(crate) fn dl_wind(host: &mut Host, image: i32, x: f32, z: f32, phase: f32) -> i32 {
    let before = host.dl.bytes().len();
    // Tried in the order SPEC-L.28.2 gives: the list and its room, the
    // image 0, the image a resource, then a second WIND for the image and
    // the numbers.
    let result = (|| {
        host.dl.may_wind()?;
        if image == 0 {
            return Err(Fault::Code(err::E_ARG));
        }
        let image = match u16::try_from(image) {
            Ok(id) if usize::from(id) <= host.images.resource_count() => id,
            _ => return Err(Fault::Code(err::E_RESOURCE)),
        };
        let wind = vy_dl::Wind { image, x, z, phase };
        if host.dl.has_wind(image) || !wind.values_valid() {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.wind(&wind)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_wind", &fault),
    }
}

pub(crate) fn dl_clouds(
    host: &mut Host,
    image: i32,
    scale: f32,
    x: f32,
    z: f32,
    strength: f32,
) -> i32 {
    let before = host.dl.bytes().len();
    // Tried in the order SPEC-L.30.2 gives: the list and its room, the
    // image 0, the image a resource that decodes, its size, then the
    // numbers. The image is decoded here, as dl_relief decodes its own: no
    // MESH need have it.
    let result = (|| {
        host.dl.may_clouds()?;
        if image == 0 {
            return Err(Fault::Code(err::E_ARG));
        }
        let image = match u16::try_from(image) {
            Ok(id) if usize::from(id) <= host.images.resource_count() => id,
            _ => return Err(Fault::Code(err::E_RESOURCE)),
        };
        host.images.ensure(image);
        let side = match host.images.get(image) {
            Ok(img) => (img.width == img.height).then_some(img.width),
            Err(e) => {
                host.host_log(format!("dl_clouds: resource {image}: {e}"));
                return Err(Fault::Code(e.code()));
            }
        };
        if !side.is_some_and(|s| s.is_power_of_two() && s <= m3::MAX_IMAGE_SIDE) {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.clouds(&vy_dl::Clouds {
            image,
            scale,
            x,
            z,
            strength,
        })?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_clouds", &fault),
    }
}

pub(crate) fn dl_relief(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32) -> i32 {
    let before = host.dl.bytes().len();
    // Tried in the order SPEC-I.2.4 gives: the list, the bytes
    // and image 0, the image as `dl_glass` tries it, then its
    // side, a second RELIEF for it and the depth.
    let result = (|| {
        host.dl.may_relief()?;
        let bytes = slice(
            host,
            mem,
            ptr,
            m3::RELIEF_ARG_BYTES as i32,
            "relief",
            m3::RELIEF_ARG_BYTES,
        )?;
        let image = i32::from_le_bytes(bytes[0..4].try_into().unwrap());
        let depth = f32::from_le_bytes(bytes[4..8].try_into().unwrap());
        if image == 0 {
            return Err(Fault::Code(err::E_ARG));
        }
        let id = match u16::try_from(image) {
            Ok(id) if usize::from(id) <= host.images.resource_count() => id,
            _ => return Err(Fault::Code(err::E_RESOURCE)),
        };
        host.images.ensure(id);
        let side = match host.images.get(id) {
            Ok(img) => (img.width == img.height).then_some(img.width),
            Err(e) => {
                host.host_log(format!("dl_relief: resource {id}: {e}"));
                return Err(Fault::Code(e.code()));
            }
        };
        let relief = vy_dl::Relief { image: id, depth };
        if !side.is_some_and(|s| s.is_power_of_two() && s <= m3::MAX_IMAGE_SIDE)
            || host.dl.has_relief(id)
            || !relief.values_valid()
        {
            return Err(Fault::Code(err::E_ARG));
        }
        host.dl.relief(&relief)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_relief", &fault),
    }
}

pub(crate) fn dl_path(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    ptr: i32,
    len: i32,
    color: i32,
    stroke_w: f32,
) -> i32 {
    let before = host.dl.bytes().len();
    let result = (|| {
        if !host.dl.is_open() {
            return Err(Fault::Code(err::E_DL_STATE));
        }
        let bytes = slice(host, mem, ptr, len, "path", limits::MAX_PATH_BYTES)?;
        host.charge_draw(bytes.len());
        let cmds = vy_dl::decode_path_cmds(&bytes).map_err(|_| Fault::Code(err::E_ARG))?;
        host.dl.path(color as u32, stroke_w, &cmds)?;
        Ok(())
    })();
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    match result {
        Ok(()) => err::OK,
        Err(fault) => host.refuse("dl_path", &fault),
    }
}

pub(crate) fn dl_clip_push(host: &mut Host, x: f32, y: f32, w: f32, h: f32, radius: f32) -> i32 {
    let before = host.dl.bytes().len();
    let code = match host.dl.clip_push(x, y, w, h, radius) {
        Ok(()) => err::OK,
        Err(code) => host.refuse("dl_clip_push", &code.into()),
    };
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    code
}

pub(crate) fn dl_clip_pop(host: &mut Host) -> i32 {
    let before = host.dl.bytes().len();
    let code = match host.dl.clip_pop() {
        Ok(()) => err::OK,
        Err(code) => host.refuse("dl_clip_pop", &code.into()),
    };
    host.charge_draw(host.dl.bytes().len().saturating_sub(before));
    code
}

// text (SPEC-5.2.5): shaping is charged per byte of text.

pub(crate) fn text_style(
    host: &mut Host,
    font_resource_id: i32,
    size_px: f32,
    weight: i32,
    color: i32,
) -> i32 {
    match host
        .text
        .style(font_resource_id, size_px, weight, color as u32)
    {
        Ok(id) => i32::from(id),
        Err(code) => {
            host.report("text_style", &code.into());
            code
        }
    }
}

pub(crate) fn text_measure(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    style_id: i32,
    max_w: f32,
    ptr: i32,
    len: i32,
) -> i64 {
    let result = (|| {
        let sid = style_u16(style_id)?;
        if host.text.get_style(sid).is_none() {
            return Err(Fault::Code(err::E_STYLE));
        }
        let text = string(host, mem, ptr, len, "text", limits::MAX_TEXT_BYTES)?;
        host.charge(text.len());
        let size = host.text.measure(sid, max_w, &text)?;
        Ok(pack_x100(size.w, size.h))
    })();
    match result {
        Ok(v) => v,
        Err(fault) => {
            host.report("text_measure", &fault);
            i64::from(fault.code())
        }
    }
}

pub(crate) fn text_caret(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    style_id: i32,
    ptr: i32,
    len: i32,
    byte_offset: i32,
) -> i64 {
    let result = (|| {
        let sid = style_u16(style_id)?;
        if host.text.get_style(sid).is_none() {
            return Err(Fault::Code(err::E_STYLE));
        }
        let text = string(host, mem, ptr, len, "text", limits::MAX_TEXT_BYTES)?;
        let offset = usize::try_from(byte_offset).map_err(|_| Fault::Code(err::E_ARG))?;
        host.charge(text.len());
        let (x, y) = host.text.caret(sid, &text, offset)?;
        Ok(pack_x100(x, y))
    })();
    match result {
        Ok(v) => v,
        Err(fault) => {
            host.report("text_caret", &fault);
            i64::from(fault.code())
        }
    }
}

// input (SPEC-5.2.6)

pub(crate) fn key_down(host: &Host, code: i32) -> i32 {
    i32::from(host.keys_down.contains(&code))
}

pub(crate) fn ime_begin(host: &mut Host, x: f32, y: f32, w: f32, h: f32) -> i32 {
    if host.caps.ime {
        host.ime_rect = Some((x, y, w, h));
        err::OK
    } else {
        host.denied("ime_begin", "ime")
    }
}

pub(crate) fn ime_end(host: &mut Host) -> i32 {
    if host.caps.ime {
        host.ime_rect = None;
        err::OK
    } else {
        host.denied("ime_end", "ime")
    }
}

// mouse lock (SPEC-E.2.1, SPEC-E.2.2): no capability; a press within
// the window and after the last release by the user or the client.
// The answer to a lock comes from the host as `POINTER_LOCK`; a
// release is answered by the runtime after the call.

pub(crate) fn pointer_lock(host: &mut Host, on: i32) -> i32 {
    match on {
        1 => {
            if host.lock != Lock::Off {
                return err::OK;
            }
            if !host.recent_press() {
                return host.refuse("pointer_lock", &err::E_GESTURE.into());
            }
            host.lock = Lock::Asked;
            host.lock_let_go = false;
            host.ask_lock(true);
            err::OK
        }
        0 => {
            if host.lock != Lock::Off {
                host.lock = Lock::Off;
                host.ask_lock(false);
                host.lock_let_go = true;
            }
            err::OK
        }
        _ => {
            host.host_log(format!("pointer_lock: E_ARG (on is {on}, not 0 or 1)"));
            err::E_ARG
        }
    }
}

// identity (SPEC appendix G): the capability `identity`, which is
// never granted without asking the user. The page gives the challenge
// of its server; the answer comes from the host as `ID_SIGNED`. The
// identity's key is never here (SPEC-G.2.5): the runtime holds the
// page to the order of SPEC-G.2.2 and passes the request on.

pub(crate) fn id_sign(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32, len: i32) -> i32 {
    let result = (|| {
        if host.id_grant == IdGrant::Off {
            return Err(Fault::Code(err::E_DENIED));
        }
        if len == 0 {
            return Err(Fault::Code(err::E_ARG));
        }
        let most = vy_abi::id::MAX_CHALLENGE as u32;
        let challenge = slice(host, mem, ptr, len, "challenge", most)?;
        let now = host.clock_ms;
        while host.id_times.front().is_some_and(|at| now - at >= 60_000) {
            host.id_times.pop_front();
        }
        let a_minute = vy_abi::id::MAX_REQUESTS_PER_MINUTE as usize;
        if host.id_waiting.is_some() || host.id_times.len() >= a_minute || host.id_last == i32::MAX
        {
            return Err(Fault::Code(err::E_RATE));
        }
        let pressed = host
            .id_press_ms
            .is_some_and(|at| now - at <= GESTURE_WINDOW_MS);
        if host.id_grant == IdGrant::Ask {
            if !pressed {
                return Err(Fault::Code(err::E_GESTURE));
            }
            // The press is used: the next question needs a
            // press of its own.
            host.id_press_ms = None;
        }
        host.charge(challenge.len());
        host.id_last += 1;
        host.id_waiting = Some(host.id_last);
        host.id_times.push_back(now);
        host.id_requests.push(IdRequest {
            id: host.id_last,
            challenge: challenge.to_vec(),
            pressed,
        });
        Ok(host.id_last)
    })();
    match result {
        Ok(id) => id,
        Err(fault) => host.refuse("id_sign", &fault),
    }
}

// Brev (SPEC appendix J): the capability `messaging`, never granted
// without asking the user. The page gives a relay's challenge, a
// recipient and a text, or an envelope; the answer comes from the
// host as `MSG_DONE`. No key is ever here (SPEC-J.2.7): the runtime
// holds the page to the order of SPEC-J.2.2 to SPEC-J.2.4 and the
// limits of SPEC-J.2.6, and passes the request on.

pub(crate) fn msg_request(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    name: &'static str,
    kind: MsgKind,
    ptr: i32,
    len: i32,
) -> i32 {
    let result = (|| {
        use vy_abi::msg;
        let denied = match kind {
            MsgKind::Device => host.msg_grant == IdGrant::Off,
            _ => host.msg_grant != IdGrant::On,
        };
        if denied {
            return Err(Fault::Code(err::E_DENIED));
        }
        let (least, most) = match kind {
            MsgKind::Device => (2, 1 + msg::MAX_CHALLENGE),
            MsgKind::Seal => (1, msg::MAX_SEAL),
            _ => (1, msg::MAX_ENVELOPE),
        };
        if len < least {
            return Err(Fault::Code(err::E_ARG));
        }
        let bytes = slice(host, mem, ptr, len, name, most as u32)?;
        let formed = match kind {
            MsgKind::Device => matches!(bytes[0], msg::OP_PUBLISH | msg::OP_PROVE),
            MsgKind::Seal => seal_form(&bytes),
            _ => true,
        };
        if !formed {
            return Err(Fault::Code(err::E_ARG));
        }
        let now = host.clock_ms;
        while host.msg_times.front().is_some_and(|at| now - at >= 60_000) {
            host.msg_times.pop_front();
        }
        if host.msg_waiting.len() >= msg::MAX_PENDING as usize
            || host.msg_times.len() >= msg::MAX_REQUESTS_PER_MINUTE as usize
            || host.msg_last == i32::MAX
        {
            return Err(Fault::Code(err::E_RATE));
        }
        let pressed = host
            .msg_press_ms
            .is_some_and(|at| now - at <= GESTURE_WINDOW_MS);
        if kind == MsgKind::Device && host.msg_grant == IdGrant::Ask {
            if !pressed {
                return Err(Fault::Code(err::E_GESTURE));
            }
            // The press is used: the next question needs
            // a press of its own.
            host.msg_press_ms = None;
        }
        host.charge(bytes.len());
        host.msg_last += 1;
        // A sealed page or origin gets no plain text: the
        // client answers `b = E_DENIED` (SPEC-K.2.1).
        let plain =
            kind == MsgKind::Open || (kind == MsgKind::Seal && crate::sealed::seals_text(&bytes));
        if plain && host.sealing != crate::Sealing::Plain {
            host.mirror.refuse(host.msg_last);
        }
        host.msg_waiting.push(host.msg_last);
        host.msg_times.push_back(now);
        host.msg_requests.push(MsgRequest {
            id: host.msg_last,
            kind,
            bytes: bytes.to_vec(),
            pressed,
        });
        Ok(host.msg_last)
    })();
    match result {
        Ok(id) => id,
        Err(fault) => host.refuse(name, &fault),
    }
}

// sound (SPEC appendix F): no capability. A page makes its sounds
// itself and has them played; what is heard, and whether anything
// is, is the client's and shows in no answer (SPEC-F.2.7).

pub(crate) fn snd_sample(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    ptr: i32,
    len: i32,
    rate: i32,
) -> i32 {
    // Tried in the order SPEC-F.2.2 gives: the length before
    // any copy, the rate, the bytes, then the quota.
    let result = (|| {
        if len < 2 || len % 2 != 0 || len > snd::MAX_SOUND_BYTES {
            return Err(Fault::Code(err::E_ARG));
        }
        if !(snd::MIN_RATE..=snd::MAX_RATE).contains(&rate) {
            return Err(Fault::Code(err::E_ARG));
        }
        // The bytes must lie in memory before the quota is tried
        // (SPEC-F.2.2), and a sound past the quota is not read
        // (SPEC-9.3.5): the range is tried without reading it.
        span(mem, ptr, len, "sound", snd::MAX_SOUND_BYTES as u32)?;
        host.sounds.room(len as usize)?;
        let bytes = slice(host, mem, ptr, len, "sound", snd::MAX_SOUND_BYTES as u32)?;
        // Paid for when the bytes are read (SPEC-9.3.5).
        host.owe((bytes.len() as u64).saturating_mul(FUEL_PER_SOUND_BYTE));
        Ok(host.sounds.add(rate as u32, &bytes))
    })();
    match result {
        Ok(id) => id as i32,
        Err(fault) => host.refuse("snd_sample", &fault),
    }
}

pub(crate) fn snd_drop(host: &mut Host, sound: i32) -> i32 {
    let living = u32::try_from(sound).is_ok_and(|id| host.sounds.drop_sound(id));
    if living {
        err::OK
    } else {
        host.refuse("snd_drop", &Fault::Code(err::E_ARG))
    }
}

pub(crate) fn snd_play(host: &mut Host, sound: i32, left: i32, right: i32, pitch: i32) -> i32 {
    // Tried in the order SPEC-F.2.4 gives: the arguments, the
    // press, then the plays of this frame.
    let fits = host.sounds.plays_id(sound)
        && (0..=snd::MAX_GAIN).contains(&left)
        && (0..=snd::MAX_GAIN).contains(&right)
        && (snd::MIN_PITCH..=snd::MAX_PITCH).contains(&pitch);
    if !fits {
        return host.refuse("snd_play", &Fault::Code(err::E_ARG));
    }
    if !host.sounds.pressed {
        return host.refuse("snd_play", &err::E_GESTURE.into());
    }
    if host.sounds.plays >= snd::MAX_PLAYS_PER_FRAME {
        return host.refuse("snd_play", &Fault::Code(err::E_QUOTA));
    }
    host.sounds.plays += 1;
    host.sounds.play(sound as u32, left, right, pitch);
    err::OK
}

/// `snd_open` (SPEC-M.2.1, SPEC-M.2.2): a sound of a file in the package.
pub(crate) fn snd_open(host: &mut Host, id: i32) -> i32 {
    let Some(file) = host.files.get(&id).cloned() else {
        return host.refuse("snd_open", &err::E_RESOURCE.into());
    };
    // The heads of its frames are gone through, here and in the window
    // again, whether or not they are right.
    let frames = file.len() / vy_abi::scene::qoa_frame_bytes(vy_abi::scene::QOA_FRAME, 1) + 1;
    host.owe((frames as u64).saturating_mul(FUEL_PER_SOUND_FRAME));
    let opened = match vy_abi::scene::Shape::read(&file) {
        None => Err(err::E_ARG),
        Some(shape) => host.sounds.room(0).map(|()| shape),
    };
    match opened {
        Ok(shape) => host.sounds.open(id as u32, shape) as i32,
        Err(code) => host.refuse("snd_open", &code.into()),
    }
}

/// `snd_scene` (SPEC-M.3.1, SPEC-M.3.2): the page's whole sound list.
pub(crate) fn snd_scene(host: &mut Host, mem: &mut dyn PageMemory, ptr: i32, count: i32) -> i32 {
    use vy_abi::scene::{Scene, HEAD_BYTES, MAX_SCENES_PER_FRAME, MAX_VOICES, VOICE_BYTES};
    let result = (|| {
        if !(0..=MAX_VOICES).contains(&count) {
            return Err(Fault::Code(err::E_ARG));
        }
        let len = HEAD_BYTES as i32 + count * VOICE_BYTES as i32;
        let bytes = slice(host, mem, ptr, len, "sound list", len as u32)?;
        // Read and tried here and in the window, and mixed there: paid
        // for whatever is answered.
        host.owe((len as u64).saturating_mul(FUEL_PER_SCENE_BYTE));
        let fits = |v: vy_abi::scene::Voice| {
            let sound = host.sounds.live.get(&v.sound);
            sound.is_some_and(|s| v.fits(s.samples, s.channels))
        };
        if !Scene::read(&bytes).is_some_and(|s| s.voices().all(fits)) {
            return Err(Fault::Code(err::E_ARG));
        }
        if !host.sounds.pressed {
            return Err(err::E_GESTURE.into());
        }
        if host.sounds.scenes >= MAX_SCENES_PER_FRAME {
            return Err(Fault::Code(err::E_QUOTA));
        }
        host.sounds.scenes += 1;
        host.sounds.set_scene(&bytes);
        Ok(err::OK)
    })();
    match result {
        Ok(ok) => ok,
        Err(fault) => host.refuse("snd_scene", &fault),
    }
}

// network (SPEC-5.2.7): the headless host answers from canned responses
// and otherwise denies; the capability gate comes first (SPEC-5.3.1),
// then the method and the byte caps (SPEC-9.3.2), then the origin gate
// (SPEC-5.2.8).

pub(crate) fn fetch_begin(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    http_method: i32,
    url_ptr: i32,
    url_len: i32,
    body_ptr: i32,
    body_len: i32,
) -> i32 {
    if !host.caps.net {
        return host.denied("fetch_begin", "net");
    }
    if method::name(http_method).is_none() {
        host.host_log(format!(
            "fetch_begin: E_ARG (method {http_method} is not 0 GET, 1 POST, 2 PUT or 3 DELETE; no request made)"
        ));
        return err::E_ARG;
    }
    let checked = (|| {
        let url = string(host, mem, url_ptr, url_len, "url", limits::MAX_URL_BYTES)?;
        let body = slice(
            host,
            mem,
            body_ptr,
            body_len,
            "body",
            limits::MAX_FETCH_BODY_BYTES,
        )?;
        Ok::<_, Fault>((url, body))
    })();
    let (url, body) = match checked {
        Err(fault) => return host.refuse("fetch_begin", &fault),
        Ok(v) => v,
    };
    let body_len = body.len();
    host.charge(url.len() + body_len);
    let Some(origin) = origin_of(&url) else {
        host.host_log(format!(
            "fetch_begin: E_ARG ({url:?} is neither https:// nor http:// to loopback)"
        ));
        return err::E_ARG;
    };
    // The origin must be one the manifest names, always: an
    // empty list, or one with no origin `origin_of` accepts,
    // reaches nothing (SPEC-5.2.8), and plain http only ever
    // reaches a listed loopback origin (SPEC-7.1.3).
    if !host.net_origins.contains(&origin) {
        host.host_log(if host.net_origins.is_empty() {
            format!(
                "fetch_begin: E_ORIGIN ({origin}: the manifest names no https:// or loopback http:// origin under net; no request made)"
            )
        } else {
            format!(
                "fetch_begin: E_ORIGIN ({origin} is not in the manifest's net list; no request made)"
            )
        });
        return err::E_ORIGIN;
    }
    if host.fetches.len() >= limits::MAX_OPEN_FETCHES as usize {
        return host.refuse("fetch_begin", &err::E_RATE.into());
    }
    if !host.net_admit((url.len() + body_len) as u64) {
        host.host_log(format!(
            "fetch_begin: E_RATE (over {NET_BYTES_PER_MINUTE} network bytes this minute; no request made)"
        ));
        return err::E_RATE;
    }
    match host.transport {
        Transport::Canned => {
            let Some(canned) = host.canned.iter().find(|r| r.url == url) else {
                return host.denied_headless("fetch_begin", "a transport");
            };
            let id = host.next_fetch_id;
            host.next_fetch_id += 1;
            host.fetches.push(Fetch {
                id,
                status: canned.status,
                body: canned.body.clone(),
                pos: 0,
                answered: true,
                delivered: false,
            });
            id
        }
        Transport::External => {
            // The host process performs the request; the body
            // arrives through `Runtime::fetch_complete`.
            let body = body.into_owned();
            let id = host.next_fetch_id;
            host.next_fetch_id += 1;
            host.fetches.push(Fetch {
                id,
                status: 0,
                body: Vec::new(),
                pos: 0,
                answered: false,
                delivered: false,
            });
            host.fetch_requests.push(FetchRequest {
                id,
                method: http_method,
                url,
                body,
            });
            id
        }
    }
}

pub(crate) fn fetch_poll(host: &mut Host, req_id: i32) -> i32 {
    if !host.caps.net {
        return host.denied("fetch_poll", "net");
    }
    // 0 while the response is on its way, 1 once `FETCH_DONE` has
    // been delivered and the body can be read.
    match host.fetch_mut("fetch_poll", req_id) {
        Ok(f) => i32::from(f.delivered),
        Err(code) => code,
    }
}

pub(crate) fn fetch_read(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    req_id: i32,
    dst_ptr: i32,
    max: i32,
) -> i32 {
    if !host.caps.net {
        return host.denied("fetch_read", "net");
    }
    let (pos, remaining, delivered) = match host.fetch_mut("fetch_read", req_id) {
        Ok(f) => (f.pos, f.body.len() - f.pos, f.delivered),
        Err(code) => return code,
    };
    if !delivered {
        host.host_log(format!(
            "fetch_read: E_ARG (request {req_id} is not readable before FETCH_DONE)"
        ));
        return err::E_ARG;
    }
    if dst_ptr < 0 || max <= 0 {
        return host.refuse("fetch_read", &err::E_ARG.into());
    }
    // The whole body is buffered (SPEC-5.2.7): 0 means the end,
    // and the end closes the request and frees the body.
    let n = remaining.min(max as usize);
    if n == 0 {
        host.fetches.retain(|f| f.id != req_id);
        return 0;
    }
    let f = host
        .fetches
        .iter_mut()
        .find(|f| f.id == req_id)
        .expect("looked up above");
    let body = &f.body[pos..pos + n];
    if !mem.write(dst_ptr as u32, n as u32, &mut |dst| {
        dst.copy_from_slice(body)
    }) {
        return host.refuse("fetch_read", &err::E_ARG.into());
    }
    f.pos += n;
    host.charge(n);
    n as i32
}

pub(crate) fn fetch_cancel(host: &mut Host, req_id: i32) -> i32 {
    if !host.caps.net {
        return host.denied("fetch_cancel", "net");
    }
    match host.fetch_mut("fetch_cancel", req_id) {
        Ok(_) => {
            host.fetches.retain(|f| f.id != req_id);
            err::OK
        }
        Err(code) => code,
    }
}

// storage (SPEC-5.2.9): a key space in host memory, capped by the quota
// (SPEC-9.3.1); the capability gate comes first (SPEC-5.3.1), then the
// byte caps (SPEC-9.3.2).

pub(crate) fn state_put(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    key_ptr: i32,
    key_len: i32,
    val_ptr: i32,
    val_len: i32,
) -> i32 {
    if !host.caps.storage {
        return host.denied("state_put", "storage");
    }
    // The key is read, since the quota depends on the value it may
    // replace; the value only once it fits (granskning 0122, fynd 1).
    let checked = (|| {
        let key = slice(
            host,
            mem,
            key_ptr,
            key_len,
            "key",
            limits::MAX_STATE_KEY_BYTES,
        )?;
        span(
            mem,
            val_ptr,
            val_len,
            "value",
            limits::MAX_STATE_VALUE_BYTES,
        )?;
        Ok::<Vec<u8>, Fault>(key.to_vec())
    })();
    let key = match checked {
        Err(fault) => return host.refuse("state_put", &fault),
        Ok(key) => key,
    };
    let old = host
        .state
        .get(&key)
        .map_or(0, |v| (key.len() + v.len()) as u64);
    let after = host.state_bytes() - old + key.len() as u64 + val_len as u64;
    if after > host.state_quota {
        return host.refuse("state_put", &err::E_QUOTA.into());
    }
    let val = match slice(
        host,
        mem,
        val_ptr,
        val_len,
        "value",
        limits::MAX_STATE_VALUE_BYTES,
    ) {
        Ok(val) => val.to_vec(),
        Err(fault) => return host.refuse("state_put", &fault),
    };
    host.charge(key.len() + val.len());
    host.state.insert(key, val);
    host.state_revision += 1;
    err::OK
}

pub(crate) fn state_get(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    key_ptr: i32,
    key_len: i32,
    dst_ptr: i32,
    max: i32,
) -> i32 {
    if !host.caps.storage {
        return host.denied("state_get", "storage");
    }
    let key = match slice(
        host,
        mem,
        key_ptr,
        key_len,
        "key",
        limits::MAX_STATE_KEY_BYTES,
    ) {
        Ok(k) => k.to_vec(),
        Err(fault) => return host.refuse("state_get", &fault),
    };
    let Some(value) = host.state.get(&key).cloned() else {
        // Nothing saved yet is a normal outcome for a page
        // (SPEC-5.2.9); noted, not warned about.
        host.log(
            LogSource::Host,
            0,
            "state_get: E_RESOURCE (no value for the key)".into(),
        );
        return err::E_RESOURCE;
    };
    // The full length is reported even above `max`; at most
    // `max` bytes are copied (SPEC-5.2.9).
    let Ok(total) = i32::try_from(value.len()) else {
        return host.refuse("state_get", &err::E_ARG.into());
    };
    let n = value.len().min(usize::try_from(max).unwrap_or(0));
    if dst_ptr < 0 || max < 0 {
        return host.refuse("state_get", &err::E_ARG.into());
    }
    if !mem.write(dst_ptr as u32, n as u32, &mut |dst| {
        dst.copy_from_slice(&value[..n])
    }) {
        return host.refuse("state_get", &err::E_ARG.into());
    }
    host.charge(n);
    total
}

pub(crate) fn state_delete(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    key_ptr: i32,
    key_len: i32,
) -> i32 {
    if !host.caps.storage {
        return host.denied("state_delete", "storage");
    }
    match slice(
        host,
        mem,
        key_ptr,
        key_len,
        "key",
        limits::MAX_STATE_KEY_BYTES,
    ) {
        Err(fault) => host.refuse("state_delete", &fault),
        Ok(key) => {
            let key = key.to_vec();
            if host.state.remove(&key).is_some() {
                host.state_revision += 1;
            }
            err::OK
        }
    }
}

// navigation (SPEC-5.2.10): the headless host has nowhere to navigate;
// the shell takes the address from `Runtime::take_navigations`.

pub(crate) fn navigate(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    url_ptr: i32,
    url_len: i32,
    replace: i32,
) -> i32 {
    match string(host, mem, url_ptr, url_len, "url", limits::MAX_URL_BYTES) {
        Ok(url) => {
            host.charge(url.len());
            if !(url.starts_with("vy://") || url.starts_with("https://")) {
                host.refuse("navigate", &err::E_ARG.into())
            } else if host.navigation {
                host.navigations.push(Navigation {
                    url,
                    replace: replace != 0,
                });
                err::OK
            } else {
                host.denied_headless("navigate", "navigation")
            }
        }
        Err(fault) => host.refuse("navigate", &fault),
    }
}

pub(crate) fn link_register(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    id: i32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    url_ptr: i32,
    url_len: i32,
) -> i32 {
    match string(host, mem, url_ptr, url_len, "url", limits::MAX_URL_BYTES) {
        Ok(url) => {
            host.charge(url.len());
            let link = Link {
                id,
                x,
                y,
                w,
                h,
                url,
            };
            if let Some(slot) = host.links.iter_mut().find(|l| l.id == id) {
                *slot = link;
                err::OK
            } else if host.links.len() < limits::MAX_LINKS_PER_FRAME as usize {
                host.links.push(link);
                err::OK
            } else {
                host.refuse("link_register", &err::E_DL_FULL.into())
            }
        }
        Err(fault) => host.refuse("link_register", &fault),
    }
}

// time and randomness (SPEC-5.2.11)

pub(crate) fn now_ms(host: &Host) -> i64 {
    host.clock_ms
}

/// `res_ready` (SPEC-M.4.1): whether a resource of the package is here.
pub(crate) fn res_ready(host: &mut Host, id: i32) -> i32 {
    let id = match u16::try_from(id) {
        Ok(id) if id > 0 && usize::from(id) <= host.images.resource_count() => id,
        _ => return host.refuse("res_ready", &err::E_RESOURCE.into()),
    };
    match host.coming.get_mut(&id) {
        None => 1,
        Some(asked) => {
            if !std::mem::replace(asked, true) {
                host.asked.push(id);
            }
            0
        }
    }
}

/// `res_read` (SPEC-L.32.1, SPEC-L.32.2): bytes of the package's raw data,
/// or how many are left with `max` 0.
pub(crate) fn res_read(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    id: i32,
    at: i32,
    dst_ptr: i32,
    max: i32,
) -> i32 {
    let Some(file) = host.files.get(&id).cloned() else {
        return host.refuse("res_read", &err::E_RESOURCE.into());
    };
    let rest = usize::try_from(at).ok().and_then(|at| file.get(at..));
    let Some(rest) = rest.filter(|_| dst_ptr >= 0 && max >= 0) else {
        return host.refuse("res_read", &err::E_ARG.into());
    };
    // A resource is 32 MB at most (SPEC-4.1.5).
    if max == 0 {
        return i32::try_from(rest.len()).unwrap_or(i32::MAX);
    }
    let bytes = &rest[..rest.len().min(max as usize)];
    if !mem.write(dst_ptr as u32, bytes.len() as u32, &mut |dst| {
        dst.copy_from_slice(bytes)
    }) {
        return host.refuse("res_read", &err::E_ARG.into());
    }
    host.owe((bytes.len() as u64).saturating_mul(FUEL_PER_FILE_BYTE));
    bytes.len() as i32
}

pub(crate) fn random(host: &mut Host, mem: &mut dyn PageMemory, dst_ptr: i32, len: i32) -> i32 {
    if dst_ptr < 0 || len < 0 {
        return host.refuse("random", &err::E_ARG.into());
    }
    // The bytes are made as they are written, and none for a range
    // outside memory: the stream is where it was after a refused call.
    if !mem.write(dst_ptr as u32, len as u32, &mut |dst| host.rng.fill(dst)) {
        return host.refuse("random", &err::E_ARG.into());
    }
    host.charge(len as usize);
    err::OK
}

// clipboard (SPEC-5.2.12): the capability gate comes first
// (SPEC-5.3.1), then the gesture window, then the arguments; the
// headless host serves the clipboard the caller gave it, if any.

pub(crate) fn clipboard_read(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    dst_ptr: i32,
    max: i32,
) -> i32 {
    if !host.caps.clipboard {
        return host.denied("clipboard_read", "clipboard");
    }
    if !host.recent_gesture() {
        return host.refuse("clipboard_read", &err::E_GESTURE.into());
    }
    let Some(clip) = host.clipboard.clone() else {
        return host.denied_headless("clipboard_read", "the clipboard");
    };
    if dst_ptr < 0 || max < 0 {
        return host.refuse("clipboard_read", &err::E_ARG.into());
    }
    let Ok(len) = i32::try_from(clip.len()) else {
        return host.refuse("clipboard_read", &err::E_ARG.into());
    };
    // `max` = 0 asks for the length; otherwise the whole
    // clipboard is copied or nothing is.
    if max == 0 {
        return len;
    }
    if len > max {
        host.host_log(format!(
            "clipboard_read: E_ARG (clipboard is {len} bytes, buffer is {max}; nothing copied)"
        ));
        return err::E_ARG;
    }
    if !mem.write(dst_ptr as u32, clip.len() as u32, &mut |dst| {
        dst.copy_from_slice(&clip)
    }) {
        return host.refuse("clipboard_read", &err::E_ARG.into());
    }
    host.charge(clip.len());
    len
}

pub(crate) fn clipboard_write(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    ptr: i32,
    len: i32,
) -> i32 {
    // A write during a copy gesture (Ctrl+C or Ctrl+X in the
    // page) needs no capability (SPEC-8.2.4): the user asked
    // for it, and a write leaks nothing.
    if !host.caps.clipboard && !host.copy_gesture {
        return host.denied("clipboard_write", "clipboard");
    }
    if let Err(fault) = span(mem, ptr, len, "text", limits::MAX_CLIPBOARD_BYTES) {
        return host.refuse("clipboard_write", &fault);
    }
    // A host without a clipboard refuses before the text is read.
    if host.clipboard.is_none() {
        return host.denied_headless("clipboard_write", "the clipboard");
    }
    match slice(host, mem, ptr, len, "text", limits::MAX_CLIPBOARD_BYTES) {
        Err(fault) => host.refuse("clipboard_write", &fault),
        Ok(bytes) => {
            let bytes = bytes.to_vec();
            host.charge(bytes.len());
            host.clipboard_written = Some(bytes.clone());
            host.clipboard = Some(bytes);
            err::OK
        }
    }
}

// semantics (SPEC-5.2.13)

pub(crate) fn sem_node(
    host: &mut Host,
    mem: &mut dyn PageMemory,
    id: i32,
    parent_id: i32,
    role: i32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    ptr: i32,
    len: i32,
) -> i32 {
    let result = (|| {
        if vy_abi::role::name(role).is_none() {
            return Err(Fault::Code(err::E_ARG));
        }
        if host.sem.len() >= limits::MAX_SEM_NODES_PER_FRAME as usize {
            return Err(Fault::Code(err::E_DL_FULL));
        }
        // One node per id and frame (SPEC-5.2.13); a set lookup,
        // so the frame's cost stays linear in its node count.
        if host.sem_ids.contains(&id) {
            return Err(Fault::Code(err::E_ARG));
        }
        let text = if len == 0 {
            String::new()
        } else {
            string(host, mem, ptr, len, "text", limits::MAX_SEM_TEXT_BYTES)?
        };
        host.frame_text_room(text.len())?;
        host.charge(text.len());
        host.sem_text_bytes += text.len();
        host.sem_ids.insert(id);
        host.sem.push(SemNode {
            id,
            parent_id,
            role,
            x,
            y,
            w,
            h,
            text,
        });
        Ok(())
    })();
    match result {
        Ok(()) => err::OK,
        // A full tree is reported once per frame, like the first
        // dropped opcode is what matters (SPEC-6.1.6).
        Err(Fault::Code(err::E_DL_FULL)) => {
            if !host.sem_full_logged {
                host.sem_full_logged = true;
                host.report("sem_node", &err::E_DL_FULL.into());
            }
            err::E_DL_FULL
        }
        Err(fault) => host.refuse("sem_node", &fault),
    }
}
