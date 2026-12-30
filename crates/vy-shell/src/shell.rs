//! The shell's model: tabs and their processes, the address bar, history,
//! capability decisions, navigation, input routing, ticks and
//! compositing. Everything the window does goes through here, and
//! nothing here needs a window: the headless screenshot and the tests
//! drive the same object.
//!
//! Threads: the UI thread owns the [`Shell`]; every tab has a reader
//! thread; the loader's workers load pages, one origin at a time on each,
//! and a worker per tab performs the page's own requests
//! ([`page::Loader`]); all of them report into one inbox ([`Incoming`])
//! and call the [`Waker`], which the window turns into a wake-up of its
//! event loop.

use crate::a11y;
use crate::address::{AddressField, Edit};
use crate::chrome::{self, Layout, PageView, Rect, Styles, TabInfo, View};
use crate::clipboard::{self, ClipboardBackend};
use crate::code_cache::{CodeCache, Pending, Settled};
use crate::compose::{blend, blit, clear, fill_blend, physical};
use crate::devtools::{self, Command, Pane};
use crate::external::{is_external, Opener};
use crate::find;
use crate::grants::{GrantStore, Resolved, IDENTITY, MESSAGING};
use crate::history::History;
use crate::ipc::{LoadRequest, ToShell, ToTab};
use crate::markdown::{self, Block};
use crate::page::{self, Check, Done, Job, LoadError, LoadedPage, Source};
use crate::process::{self, Inbound, TabConnection, TabId};
use crate::selection::{self, Caret, Selection};
use crate::storage;
use crate::tab::pack_capabilities;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use vy_abi::{cap, event, key, modifier};
use vy_audio::Listening;
use vy_manifest::Manifest;
use vy_render::{ImageCache, RasterPath, Renderer, RgbaImage, TextEngine};
use vy_runtime::{Capabilities, Link, RandomSource, SemNode};

/// Milliseconds between frames of an animating page, and the headless
/// clock's step per tick.
pub const FRAME_MS: i64 = 16;
/// The commit this client was built from, when the build says
/// (`VY_BUILD_COMMIT`, set by `tools/repro_env.sh`): devtools' "Bildtid"
/// pane names its first twelve characters beside the version, since a
/// release and a build of a later commit carry the same version.
const BUILD_COMMIT: Option<&str> = option_env!("VY_BUILD_COMMIT");
/// Font scale steps (Ctrl+Plus/Minus).
const ZOOM_STEPS: [f32; 9] = [0.5, 0.67, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 2.0];
/// Log lines kept per tab.
const MAX_TAB_LOGS: usize = 200;
/// How long after a user gesture in a tab (a pointer release or a key
/// press delivered to its page) the page's `navigate` to an `https://`
/// address may open the system browser (SPEC-2.1.7): the same second as
/// SPEC-5.2.12 gives `clipboard_read`. One open per gesture.
pub const GESTURE_WINDOW_MS: i64 = 1000;
/// How long the capability question has to have been up before a click
/// on "Tillåt" counts (SPEC-8.2.3): a page that makes the shell ask
/// right before the user's next click (a reload on pointer movement)
/// gets nothing from it. "Neka" always counts. For a question in the
/// shell's row it is the time the question has been in sight
/// (SPEC-11.3.8; `watch_row`).
pub const DIALOG_ARM_MS: i64 = 700;

/// How long a page may take to load in a window, from the module handed
/// to its tab's process until `vy_init` has answered: checked, compiled,
/// instantiated and started (SPEC-9.3.10). Arena, the largest page, loads
/// in about a second in a release build on a 2-core machine, so a laptop
/// twice as slow has a fifth of it; a module that takes longer is one of
/// those SPEC-9.3.9 does not count. A debug build compiles about ten times
/// slower (Arena 12 s, Hopp 3D 5 s in a tab process) and is given 120 s
/// (`docs/notes/laddvakt.md`). For every whole MiB of module there is
/// [`LOAD_DEADLINE_PER_MIB`] more.
pub const LOAD_DEADLINE: Duration = if cfg!(debug_assertions) {
    Duration::from_secs(120)
} else {
    Duration::from_secs(10)
};

/// What each whole MiB of a page's module adds to [`LOAD_DEADLINE`]
/// (SPEC-9.3.10): a game of 6.6 MB took 8 s to compile on one core of a
/// fast machine, more than the ten seconds on many
/// (`docs/notes/lang-laddning.md`).
pub const LOAD_DEADLINE_PER_MIB: Duration = Duration::from_secs(5);

/// How a stop at the load deadline begins (SPEC-9.3.10).
const LOAD_STOPPED: &str = "load stopped after";
/// How a stop by the memory watch begins (macOS, SPEC-9.3.10).
const MEMORY_STOPPED: &str = "load stopped at";
/// What the reason says of a tab process that ended while its page loaded.
const ENDED_LOADING: &str = "Den avslutades medan sidan laddades.";
/// How often the shell looks at a loading tab process's memory where the
/// system has no limit it can set (macOS, SPEC-9.3.10).
#[cfg(target_os = "macos")]
const MEMORY_WATCH: Duration = Duration::from_millis(100);

/// How long after the shell let a page's code run it asks the tab for
/// what the page stored (SPEC-9.5.4): what a page saves is on disk about
/// this long after the change, without the tab being hidden, reloaded or
/// closed, so a client that is ended abruptly loses a second's changes.
pub const STORAGE_SAVE_MS: i64 = 1000;
/// How often the shell looks whether the page whose marker says it
/// sounds still does (SPEC-F.2.8).
const SOUND_MARK_MS: i64 = 250;
/// The marker of a page that sounds stays this long after its last
/// sound ended, so that it does not blink with every step of a game.
const SOUND_HOLD_MS: i64 = 1_500;
/// How long the address field says how the user listens after they said
/// so (SPEC-11.3.15).
const LISTENING_MS: i64 = 2_500;
/// The file in the data directory that keeps what they said.
const LISTENING_FILE: &str = "listening.txt";
/// A tab whose page has held the mouse lock is closed by the keyboard
/// only with a second press within this long of the first (SPEC-11.3.7).
pub const CLOSE_AGAIN_MS: i64 = 2_000;

/// How long after a touch a tab is asked for its page's storage, given
/// what its last answer held (SPEC-9.5.4): [`STORAGE_SAVE_MS`], and as
/// much again for every whole megabyte. The whole storage is sent and
/// written each time, on the thread that serves every tab, so a page
/// that keeps changing a large storage is written at about a megabyte a
/// second whatever its quota (granskning 0017:2); up to a megabyte, which
/// is what a page gets without the user being asked (SPEC-8.2.3), the
/// wait is the second.
pub fn storage_save_delay_ms(saved_bytes: u64) -> i64 {
    STORAGE_SAVE_MS * (1 + (saved_bytes >> 20) as i64)
}

/// Something that wakes the UI thread after a message was put in the inbox.
#[derive(Clone)]
pub struct Waker(Arc<dyn Fn() + Send + Sync>);

impl Waker {
    /// A waker from a closure.
    pub fn new(f: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }
    /// A waker that does nothing (a driver that polls the inbox itself).
    pub fn none() -> Self {
        Self(Arc::new(|| {}))
    }
    /// Wake.
    pub fn wake(&self) {
        (self.0)();
    }
}

/// What arrives in the shell's inbox from its threads.
#[derive(Debug)]
pub enum Incoming {
    /// From a tab's reader: the tab, the navigation the process belongs
    /// to (a message from an earlier process of the same tab is dropped),
    /// and the message.
    Tab(TabId, u64, Inbound),
    /// From the loader.
    Load(Done),
    /// From the thread that holds the user's identity (SPEC-G.2.5).
    Wallet(crate::identity::Done),
}

/// Who drew the 3D layer of the page the window drew last (SPEC-D.7.7,
/// SPEC-11.3.4): the window says each once on stderr
/// ([`Shell::take_layer_line`]), and the Windows test build reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerDrawer {
    /// The GPU.
    Gpu,
    /// The CPU's reference.
    Cpu,
    /// Nobody: too heavy to draw without a GPU (SPEC-11.3.4).
    LeftOut,
    /// Nobody: too heavy for this GPU (SPEC-11.3.4).
    TooSlow,
}

impl LayerDrawer {
    /// The window's line for it.
    pub fn line(self) -> &'static str {
        match self {
            Self::Gpu => "3D layer drawn by the GPU",
            Self::Cpu => "3D layer drawn by the CPU",
            Self::LeftOut => "3D layer left out, too heavy to draw without a GPU (SPEC-11.3.4)",
            Self::TooSlow => "3D layer left out, too heavy for this GPU (SPEC-11.3.4)",
        }
    }
}

/// How the shell is set up.
pub struct Config {
    /// The executable started as a tab process; `None` runs tabs on
    /// threads of this process (tests only; no isolation, and then no
    /// compilation cache either, whatever `code_cache` says).
    pub exe: Option<PathBuf>,
    /// Grants, page storage, caches and keys live here.
    pub data_dir: PathBuf,
    /// Deterministic clock and random source, for screenshots and tests.
    pub headless: bool,
    /// Opens `https://` addresses (SPEC-2.1.7).
    pub opener: Box<dyn Opener>,
    /// The clipboard behind Ctrl+C/V/X and the pages' `clipboard_*`
    /// (SPEC-5.2.12): the system's in a window, memory headless.
    pub clipboard: Box<dyn ClipboardBackend>,
    /// Wakes the UI thread.
    pub waker: Waker,
    /// Where compiled code of modules is kept between loads (SPEC-13.1.4,
    /// SPEC-9.4.2): a directory of the user's own. `None` is no cache:
    /// every load compiles, as a screenshot and the conformance suite do.
    /// Used only when `exe` is set: kept code runs in a tab process and
    /// nowhere else.
    pub code_cache: Option<PathBuf>,
}

/// The pointer the window should show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    /// The arrow.
    Arrow,
    /// A hand, over a link.
    Hand,
    /// An I-beam, over the address field.
    Text,
}

#[derive(Clone, Debug, PartialEq)]
enum State {
    Empty,
    Loading,
    Running,
    Failed(LoadError),
    Rejected(String),
    Stopped(String),
    Gone(String),
}

/// The question about identity that is up for a tab (SPEC-G.2.1).
#[derive(Clone, Debug, PartialEq, Eq)]
enum IdAsk {
    /// Nobody is logged in to the client: log in and be asked, or say
    /// no. A no can be given without an identity, so that a no says
    /// nothing of whether there is one.
    Login,
    /// May the page know that the user is this account?
    Who(crate::identity::Who),
}

/// The file in the data directory that names the ID service of the last
/// login that went well.
const ID_SERVICE_FILE: &str = "id-service.txt";

/// The ID service the login form names when the user has chosen none:
/// VyberWeb's own, the one its start page leads to. It is a name the
/// client ships with, never a host a page names (review 0069:4), and the
/// user sees it in the form and can write another.
pub const DEFAULT_ID_SERVICE: &str = "www.vyber.se";

/// The ID service the login form opens with, from the one the client was
/// started for or the one kept from the last login (`named`): that one
/// when it is a plain host name, else VyberWeb's own.
pub fn chosen_service(named: Option<String>) -> String {
    named
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 255 && s.chars().all(|c| c.is_ascii_graphic()))
        .unwrap_or_else(|| DEFAULT_ID_SERVICE.to_string())
}

mod brev;

/// A page's request for an assertion, while it has no answer
/// (SPEC-G.2.3).
struct IdPending {
    /// The request's id, as the tab's runtime gave it.
    request: i32,
    /// The question of the page's server.
    challenge: Vec<u8>,
    /// The ticket of the wallet's job, once the assertion is being
    /// made; `None` while the user is asked.
    ticket: Option<u64>,
}

/// One tab.
struct Tab {
    id: TabId,
    conn: Option<TabConnection>,
    /// Counts navigations, so a late result for an earlier one is dropped.
    generation: u64,
    source: Option<Source>,
    display: String,
    origin: Option<String>,
    manifest: Option<Manifest>,
    title: String,
    state: State,
    history: History,
    trusted: bool,
    /// Where the user's answers about the page's capabilities are kept
    /// (SPEC-9.2.1): its origin when the page is trusted, its origin and
    /// key when SPEC-7.4.7 covers it, and nowhere for any other page in
    /// restricted mode, whose capabilities nobody grants (SPEC-7.4.3).
    grant_scope: Option<String>,
    /// The capabilities the user may grant or revoke here: every one the
    /// page requests when it is trusted, `net` to its own origin when
    /// SPEC-7.4.7 covers it, none otherwise.
    grantable: Vec<&'static str>,
    /// The page is one SPEC-7.4.7 covers: its question about `net` says
    /// that its publisher is not confirmed.
    unconfirmed: bool,
    /// Why the page is restricted, short and in Swedish, for the chrome
    /// beside "begränsat läge" (SPEC-7.4.3); `None` when trusted or when
    /// the page is a local file.
    restriction: Option<&'static str>,
    caps: Vec<Resolved>,
    asks: VecDeque<&'static str>,
    is_localhost: bool,
    /// The class of the page's own address (SPEC-9.5.3), from its fetch:
    /// what its requests may reach.
    net_class: vy_proto::NetClass,
    /// The manifest's `net` origins as `vy_runtime::origin_of` writes
    /// them (SPEC-5.2.8): the only origins a request may go to. Decided
    /// here, in the main process; the tab process is not trusted to.
    net_origins: Vec<String>,
    /// The page's storage quota in bytes (SPEC-9.3.1).
    storage_quota_bytes: u64,
    /// The page's styles, mirrored from the tab (SPEC-9.1.2).
    text: TextEngine,
    images: ImageCache,
    display_list: Vec<u8>,
    /// The page's rasterizer (SPEC-11.3.2): the reference headless, the
    /// fast path, byte for byte the same, in the window. Its image is the
    /// page's last frame.
    raster: Renderer,
    /// The physical size and scale `raster` last drew the current list
    /// at; `None` when the list changed since.
    rendered: Option<(u32, u32, f32)>,
    links: Vec<Link>,
    sem: Vec<SemNode>,
    has_tree: Option<bool>,
    /// The page's last frame was drawn without its 3D layer, for want of
    /// a GPU or because the GPU takes too long over it (SPEC-11.3.4): the
    /// chrome says which. `None` when it was not left out.
    layer_left_out: Option<LayerDrawer>,
    /// The tab's log has said so, once a page.
    layer_left_out_logged: bool,
    loaded: bool,
    /// The page of the tab's process was loaded and its `vy_init`
    /// returned: only then is the storage the process answers with the
    /// page's. A process whose load failed, or was let go of before it
    /// answered, has none, and says "empty" (SPEC-5.2.9).
    started: bool,
    tick_pending: bool,
    wants_more: bool,
    tick_due: bool,
    frames: u64,
    sent_size: (u32, u32, f32),
    zoom: f32,
    ime: Option<(f32, f32, f32, f32)>,
    /// Log lines with the frame count they came at (devtools "Logg").
    logs: VecDeque<(u64, String)>,
    net_window: crate::netlimit::NetBudget,
    pressed_link: Option<String>,
    hidden: bool,
    under_min: bool,
    /// Clock reading of the last user gesture delivered to the page (a
    /// pointer release or a key press) that no external open has used.
    gesture_ms: Option<i64>,
    /// Clock reading of the last gesture delivered to the page that may
    /// give it the mouse lock (SPEC-E.2.7): a pointer press or release, a
    /// key or text; and whether one has come since the last release by
    /// the user or the client.
    lock_gesture_ms: Option<i64>,
    gesture_since_release: bool,
    /// The page loaded now has been given the mouse lock: Ctrl+W closes
    /// the tab only when pressed again (SPEC-11.3.7).
    held_lock: bool,
    /// The shell has delivered a press to the page that is loaded now
    /// (SPEC-F.2.5), so what the page plays may be heard (SPEC-F.2.9).
    sound_pressed: bool,
    /// The log of a replayed recording has been told that its plays are
    /// not taken: once, not once for each play.
    sound_refused: bool,
    /// What the tab's runtime has been told the page may ask of identity
    /// (`ipc::ID_OFF`, `ID_ASK`, `ID_ON`; SPEC-G.2.2).
    id_state: u8,
    /// The page's request for an assertion that has no answer yet
    /// (SPEC-G.2.3): its id, the question of its server, and what it
    /// waits for.
    id_pending: Option<IdPending>,
    /// The user is asked whether the page may know who they are
    /// (SPEC-G.2.1): who, as the question says it, or that nobody is
    /// logged in.
    id_ask: Option<IdAsk>,
    /// Clock reading of the last press the shell gave the page, made by
    /// the user, that has not led to a question about identity
    /// (SPEC-G.2.5): a press is good for one.
    id_press_ms: Option<i64>,
    /// When the page's requests of the last minute came: the shell
    /// counts them itself (SPEC-G.2.5).
    id_times: std::collections::VecDeque<i64>,
    /// What the tab's runtime has been told the page may ask of Brev
    /// (`ipc::ID_OFF`, `ID_ASK`, `ID_ON`; SPEC-J.2.1).
    msg_state: u8,
    /// The page's requests of Brev that have no answer yet, oldest first
    /// (SPEC-J.2.5).
    msg_pending: Vec<brev::MsgPending>,
    /// A sealed page's letters, drafts and search (SPEC-K.2.13).
    sealed: Option<vy_sealed::Instance>,
    /// The page before this one left while a box of the client's had the
    /// keys: this one gets no key but Tab, and no text, until the user's
    /// press or Tab (SPEC-K.4.1).
    keys_kept: bool,
    /// The question of Brev the user is asked for this tab (SPEC-J.2.1,
    /// SPEC-J.2.3).
    msg_ask: Option<brev::MsgAsk>,
    /// The last press the shell gave the page, made by the user, that
    /// has not led to a question of Brev (SPEC-J.2.7).
    msg_press_ms: Option<i64>,
    /// When the page's requests of Brev of the last minute came: the
    /// shell counts them itself (SPEC-J.2.7).
    msg_times: std::collections::VecDeque<i64>,
    /// Clock reading at which the question now shown for this tab
    /// appeared, for arming its "Tillåt" or "Rensa" (`DIALOG_ARM_MS`).
    ask_since: Option<i64>,
    /// The user chose "Rensa sidans lagring" for this tab and has not
    /// answered the question yet; it is asked before any capability is.
    clear_ask: bool,
    /// Clock reading of the last copy gesture (Ctrl+C or Ctrl+X) delivered
    /// to the page that no `clipboard_write` has used yet (SPEC-8.2.4).
    copy_gesture_ms: Option<i64>,
    /// The clipboard as the tab's runtime holds it, for `clipboard_read`:
    /// what it last wrote or was last sent; `None` before the load.
    clipboard_sent: Option<Vec<u8>>,
    /// The semantic node holding keyboard focus, as the tab reports it
    /// (SPEC-10.3.1).
    focus: Option<i32>,
    /// The host's text selection in the page (SPEC-10.2.2).
    selection: Selection,
    /// The selection's highlight in page coordinates, for the frame count
    /// and selection it was computed for.
    selection_rects: Option<(u64, Selection, Vec<Rect>)>,
    /// The file the tab's session is recorded to (devtools, SPEC-11.4.1):
    /// the frames the main process sends the tab's next process.
    record: Option<PathBuf>,
    /// The recording this tab replays; its last frame stays when the
    /// replay ends.
    replay: Option<PathBuf>,
    /// Live reload: the hash of the page as its server last answered,
    /// and whether a check is under way.
    live_version: Option<[u8; 32]>,
    check_pending: bool,
    /// The OS sandbox of the tab's process (SPEC-9.1.3): what the main
    /// process put around it and what the process reported of its own
    /// lockdown before any page code ran in it. `None` until then, and
    /// always for a thread-backed tab, which has no process of its own.
    sandbox: Option<crate::sandbox::Report>,
    /// A loaded page waiting to start because a process let go of for its
    /// origin has not answered with its storage yet (SPEC-5.2.9).
    parked: Option<Box<LoadedPage>>,
    /// The compilation cache's part in the tab's load (SPEC-9.4.2): the
    /// key the main process made for the module it sent, and what the
    /// tab reported back. `None` when the cache is off for the load.
    code: Option<CodeLoad>,
    /// Set when the shell sends the tab's process anything: page code
    /// may run on it and store something. [`Shell::poll`] turns it into
    /// `save_at` (SPEC-9.5.4).
    touched: std::cell::Cell<bool>,
    /// Clock reading at which the tab is next asked for its page's
    /// storage; `None` when nothing was sent to it since the last ask.
    save_at: Option<i64>,
    /// The bytes (keys and values) of the last storage the tab's process
    /// answered an ask with: what sets the wait before the next ask
    /// ([`storage_save_delay_ms`]).
    saved_bytes: u64,
    /// What its page had when it began or was last saved: only what it has
    /// changed since is written (SPEC-9.5.4).
    seen: storage::Seen,
    /// The tab's process was asked for its page's storage and has not
    /// answered: the one snapshot that is taken from it.
    snapshot_asked: bool,
    /// When the page's load was handed to the tab's process, until
    /// `vy_init` has answered: what the load deadline counts from
    /// (SPEC-9.3.10).
    load_sent: Option<Instant>,
    /// What the size of its module adds to the deadline
    /// ([`LOAD_DEADLINE_PER_MIB`]).
    load_longer: Duration,
    /// The navigation whose end has been told ([`Tab::tell_end`]).
    told: Option<u64>,
    /// The memory the tab's process may use for its page
    /// (`sandbox::memory_cap`, SPEC-9.3.10).
    memory_cap: usize,
    /// Why the shell ended the tab's process itself while its page
    /// loaded: what the tab says when the process is gone (SPEC-9.3.10).
    load_stop: Option<String>,
}

/// A load the compilation cache is on for.
struct CodeLoad {
    /// The main process's key for the module, and whether code was offered.
    pending: Pending,
    /// What the tab said, once: from the cache or compiled, and the
    /// microseconds it took.
    reported: Option<(bool, u32)>,
}

impl Tab {
    fn new(id: TabId, raster: RasterPath) -> Self {
        Self {
            id,
            conn: None,
            generation: 0,
            source: None,
            display: String::new(),
            origin: None,
            manifest: None,
            title: String::new(),
            state: State::Empty,
            history: History::new(),
            trusted: false,
            grant_scope: None,
            grantable: Vec::new(),
            unconfirmed: false,
            restriction: None,
            caps: Vec::new(),
            asks: VecDeque::new(),
            is_localhost: false,
            net_class: vy_proto::NetClass::Public,
            net_origins: Vec::new(),
            storage_quota_bytes: 0,
            text: TextEngine::new(),
            images: ImageCache::empty(0),
            display_list: Vec::new(),
            raster: Renderer::new(raster),
            rendered: None,
            links: Vec::new(),
            sem: Vec::new(),
            has_tree: None,
            layer_left_out: None,
            layer_left_out_logged: false,
            loaded: false,
            started: false,
            tick_pending: false,
            wants_more: false,
            tick_due: false,
            frames: 0,
            sent_size: (0, 0, 0.0),
            zoom: 1.0,
            ime: None,
            logs: VecDeque::new(),
            net_window: crate::netlimit::NetBudget::default(),
            pressed_link: None,
            hidden: false,
            under_min: false,
            gesture_ms: None,
            lock_gesture_ms: None,
            sound_pressed: false,
            sound_refused: false,
            gesture_since_release: true,
            held_lock: false,
            id_state: crate::ipc::ID_OFF,
            id_pending: None,
            id_ask: None,
            id_press_ms: None,
            id_times: std::collections::VecDeque::new(),
            msg_state: crate::ipc::ID_OFF,
            msg_pending: Vec::new(),
            sealed: None,
            keys_kept: false,
            msg_ask: None,
            msg_press_ms: None,
            msg_times: std::collections::VecDeque::new(),
            ask_since: None,
            clear_ask: false,
            copy_gesture_ms: None,
            clipboard_sent: None,
            focus: None,
            selection: Selection::default(),
            selection_rects: None,
            record: None,
            replay: None,
            live_version: None,
            check_pending: false,
            sandbox: None,
            parked: None,
            code: None,
            touched: std::cell::Cell::new(false),
            save_at: None,
            saved_bytes: 0,
            seen: storage::Seen::default(),
            snapshot_asked: false,
            load_sent: None,
            load_longer: Duration::ZERO,
            told: None,
            memory_cap: crate::sandbox::DEFAULT_MEMORY_LIMIT,
            load_stop: None,
        }
    }

    /// Take the tab's recent user gesture, if there is one at `now`:
    /// true at most once per gesture.
    fn take_gesture(&mut self, now: i64) -> bool {
        self.gesture_ms
            .take()
            .is_some_and(|at| now - at <= GESTURE_WINDOW_MS)
    }

    /// Take the tab's recent copy gesture (SPEC-8.2.4), if there is one at
    /// `now`: one `clipboard_write` without the capability per gesture.
    fn take_copy_gesture(&mut self, now: i64) -> bool {
        self.copy_gesture_ms
            .take()
            .is_some_and(|at| now - at <= GESTURE_WINDOW_MS)
    }

    /// The question now shown appeared at `now`, if there is one.
    fn ask_shown(&mut self, now: i64) {
        self.ask_since = self.question().is_some().then_some(now);
    }

    /// What the user is asked about this tab now: whether to clear its
    /// page's storage, when they chose that, else the first capability
    /// the page waits for an answer on.
    fn question(&self) -> Option<chrome::Ask<'_>> {
        match (&self.origin, self.clear_ask) {
            (Some(origin), true) => Some(chrome::Ask::ClearStorage(origin)),
            // The page asked who the user is, at a press: its question
            // comes before those of its load.
            (Some(origin), false) if self.id_ask.is_some() => {
                let host = origin.strip_prefix("vy://").unwrap_or(origin);
                let unconfirmed = self.unconfirmed;
                Some(match self.id_ask.as_ref()? {
                    IdAsk::Login => chrome::Ask::Login { host, unconfirmed },
                    IdAsk::Who(who) => chrome::Ask::Identity {
                        host,
                        name: &who.name,
                        service: &who.service,
                        unconfirmed,
                    },
                })
            }
            // The page asked something of Brev, at a press (SPEC-J.2.1,
            // SPEC-J.2.3).
            (Some(origin), false) if self.msg_ask.is_some() => {
                let host = origin.strip_prefix("vy://").unwrap_or(origin);
                let sealed = self.sealed.is_some();
                Some(
                    self.msg_ask
                        .as_ref()?
                        .question(host, self.unconfirmed, sealed),
                )
            }
            _ => self.asks.front().map(|cap| match *cap {
                "net" if self.unconfirmed => chrome::Ask::Unconfirmed(
                    self.origin
                        .as_deref()
                        .and_then(|o| o.strip_prefix("vy://"))
                        .unwrap_or(""),
                ),
                cap => chrome::Ask::Capability(
                    self.origin
                        .as_deref()
                        .and_then(|o| o.strip_prefix("vy://"))
                        .unwrap_or(""),
                    cap,
                ),
            }),
        }
    }

    /// Whether a request the page wants made may be made (SPEC-5.2.8,
    /// SPEC-5.3.1): `net` must be granted now, and the URL's origin must
    /// be one the manifest named. The tab process applies the same rule
    /// before asking, but it runs page code, so the main process decides
    /// (SPEC-2.1.4: no ambient authority).
    fn request_verdict(&self, url: &str) -> Result<(), i32> {
        if !self.capabilities().has(cap::NET) {
            return Err(vy_abi::err::E_DENIED);
        }
        let Some(origin) = vy_runtime::origin_of(url) else {
            return Err(vy_abi::err::E_ORIGIN);
        };
        if !self.net_origins.contains(&origin) {
            return Err(vy_abi::err::E_ORIGIN);
        }
        // Plain http (loopback only, SPEC-7.1.3) goes to the page's own
        // loopback origin and nowhere else, whatever the user granted: a
        // remote page never reaches localhost, a localhost page never
        // another local port. One rule, the runtime's.
        let page = self
            .origin
            .as_deref()
            .and_then(|o| o.strip_prefix("vy://"))
            .unwrap_or("");
        if !vy_runtime::plain_http_allowed(&origin, page) {
            return Err(vy_abi::err::E_ORIGIN);
        }
        Ok(())
    }

    /// Says once on standard error that the page did not open, or stopped,
    /// and why: what one who asks for help with it can send.
    fn tell_end(&mut self) {
        let why = match &self.state {
            State::Failed(e) => e.title().to_string(),
            State::Rejected(why) | State::Stopped(why) | State::Gone(why) => why.clone(),
            State::Empty | State::Loading | State::Running => return,
        };
        if self.told.replace(self.generation) != Some(self.generation) {
            eprintln!("vy-shell: {}: {why}", self.display);
        }
    }

    fn running(&self) -> bool {
        self.loaded && self.state == State::Running && self.conn.is_some()
    }

    fn send(&self, msg: &ToTab) {
        if let Some(c) = &self.conn {
            c.send(msg);
            // The ask itself runs no page code.
            if !matches!(msg, ToTab::SaveStorage) {
                self.touched.set(true);
            }
        }
    }

    fn log(&mut self, line: String) {
        if self.logs.len() == MAX_TAB_LOGS {
            self.logs.pop_front();
        }
        self.logs.push_back((self.frames, line));
    }

    fn badges(&self) -> Vec<(&'static str, bool)> {
        self.caps.iter().map(|r| (r.name, r.granted)).collect()
    }

    fn capabilities(&self) -> Capabilities {
        let mut caps = Capabilities::default();
        for r in &self.caps {
            if r.granted {
                caps.grant(r.name);
            }
        }
        caps
    }

    fn link_at(&self, x: f32, y: f32) -> Option<&Link> {
        self.links
            .iter()
            .rev()
            .find(|l| x >= l.x && y >= l.y && x < l.x + l.w && y < l.y + l.h)
    }
}

/// Most retired tab processes whose storage answer is still awaited.
const MAX_RETIRED: usize = 64;

/// A tab process the shell let go of (a navigation, a reload, a closed
/// tab) and what its last [`ToShell::Storage`] needs to be saved: the
/// answer to its `Shutdown` arrives under a generation the tab no longer
/// has, or for a tab that is gone, and is saved under the origin, grant
/// and quota the process had (SPEC-5.2.9, SPEC-5.1.5).
struct Retired {
    tab: TabId,
    generation: u64,
    origin: String,
    storage_granted: bool,
    quota: u64,
    /// What the process answers with is not saved: the user cleared the
    /// origin's storage after the process was let go of (the answer is
    /// what was cleared), or the process's page never started (the answer
    /// is the empty storage of a process without a page, and saving it
    /// would erase what the origin has).
    discard: bool,
    /// The process was asked for a snapshot of its page's storage before
    /// it was let go of and had not answered: one may still come, ahead
    /// of its last word, and is saved (SPEC-9.5.4).
    snapshot_asked: bool,
    /// What its page had when it began or was last saved.
    seen: storage::Seen,
}

/// The find bar (Ctrl+F) and its search of the active page's tree.
struct Find {
    /// The query as typed; its committed text follows every edit, so the
    /// query stays when the field loses focus.
    field: AddressField,
    matches: Vec<find::Match>,
    current: Option<usize>,
    /// The tab, its frame count and the query the matches are for.
    key: Option<(TabId, u64, String)>,
    /// `SCROLL` events sent towards the current match so far, and whether
    /// another may follow once the page has drawn again.
    scroll_steps: u32,
    scrolling: bool,
    /// The highlight, for the search and current match it was made for.
    rects: Option<(FindKey, Vec<(Rect, bool)>)>,
}

/// The devtools panel (F12).
struct Devtools {
    pane: Pane,
    /// First line shown.
    scroll: usize,
    /// The op of the frame outlined over the page.
    selected_op: Option<usize>,
    /// What the last recording command did.
    status: String,
    /// What the last action of the "Studio" pane did ("Rensa cache").
    note: String,
    /// Hit rectangles from the last draw, in window coordinates.
    hits: Vec<(Rect, chrome::DevHit)>,
    /// The panel as last rasterized: its list and pixels.
    cache: Option<(Vec<u8>, u32, u32, RgbaImage)>,
}

/// What a find highlight was computed for: the tab, its frame count, the
/// query and the current match.
type FindKey = (TabId, u64, String, Option<usize>);

impl Find {
    fn new() -> Self {
        Self {
            field: AddressField::new(),
            matches: Vec::new(),
            current: None,
            key: None,
            scroll_steps: 0,
            scrolling: false,
            rects: None,
        }
    }

    fn query(&self) -> String {
        self.field.text().to_string()
    }
}

/// The shell.
pub struct Shell {
    config: Config,
    inbox_rx: Receiver<Incoming>,
    inbox_tx: Sender<Incoming>,
    loader: page::Loader,
    grants: GrantStore,
    tabs: Vec<Tab>,
    active: usize,
    next_id: TabId,
    address: AddressField,
    width: f32,
    height: f32,
    scale: f32,
    chrome_text: TextEngine,
    styles: Styles,
    layout: Layout,
    frame: RgbaImage,
    frame_dirty: bool,
    /// What the frame says changed while it was composited (the chrome is
    /// drawn before the page): the next [`Shell::frame`] composites again.
    compose_again: bool,
    /// Set when `frame` is nothing but the chrome with the page's area
    /// left clear for the window to draw the page under (the GL path),
    /// to that area: a new frame of the page then changes no pixel of
    /// `frame`, and `compose` leaves it as it is.
    frame_plain: Option<(i64, i64, i64, i64)>,
    /// Counts the compositions that may have changed `frame`
    /// ([`Shell::frame_serial`]).
    frame_serial: u64,
    /// True when the window draws the page itself (the GL path): the
    /// composited frame leaves the page area transparent, and
    /// [`Shell::page_layer`] says what to draw there.
    page_layer: bool,
    /// The pages are drawn in a window, which draws a 3D layer without a
    /// GPU only when it is light (SPEC-11.3.4); headless, every layer is
    /// drawn.
    light_layers: bool,
    /// Who drew the 3D layer of the last page frame drawn; `None` when
    /// it had none.
    layer_drawer: Option<LayerDrawer>,
    /// Which of [`LayerDrawer`]'s lines the window has said.
    layer_said: [bool; 4],
    /// What charging that layer took on the GL path.
    layer_charge: Option<std::time::Duration>,
    /// Where the page went in the last composition, in layer mode.
    layer: Option<LayerPlace>,
    /// The window's raster path, for the tabs' logs (devtools).
    raster_line: Option<String>,
    /// What the window's last frames took (devtools, "Bildtid"), and the
    /// screen's refresh rate when the window knows it.
    pace: crate::pace::Meter,
    screen_mhz: Option<u32>,
    /// The chrome as last rasterized: its list and pixels, reused while
    /// the list is the same (a page frame changes nothing in it).
    chrome_cache: Option<(Vec<u8>, u32, u32, u32, RgbaImage)>,
    pointer: (f32, f32),
    in_page: bool,
    buttons: i32,
    modifiers: i32,
    /// The tab the mouse is locked for (SPEC appendix E): the window
    /// hides and holds the pointer while this is set; and whether the
    /// page has been told, which happens once the window holds it.
    lock: Option<TabId>,
    lock_told: bool,
    /// The window is in full screen (SPEC-11.3.9), and only by the user;
    /// and whether its rows had given way at the last tick.
    fullscreen: bool,
    was_bare: bool,
    /// The locked mouse's movement not yet given to the page: at most one
    /// `POINTER_DELTA` a frame, with the sum (SPEC-E.2.3).
    lock_delta: (f32, f32),
    /// The gamepad and the page it is for (SPEC appendix L.33).
    pad: PadFor,
    /// The Escape that let go of the lock is down: its release is the
    /// shell's too (SPEC-E.2.4).
    escape_held: bool,
    /// What the pages play (SPEC appendix F): the sounds, the mix and,
    /// in a window, the machine's sound output.
    audio: crate::audio::Audio,
    /// The marker of a page that sounds as the chrome last drew it
    /// (SPEC-F.2.8), and when to look again whether it still does.
    sound_shown: Option<bool>,
    sound_check: i64,
    /// The first Ctrl+W on a tab whose page has held the lock, and when:
    /// a second within [`CLOSE_AGAIN_MS`] closes it (SPEC-11.3.7).
    close_armed: Option<(TabId, i64)>,
    /// The tab that last sounded while it was shown, and when: its
    /// marker stays `SOUND_HOLD_MS` from then.
    sound_last: Option<(TabId, i64)>,
    /// The marker may change by itself (a sound ends, the hold runs
    /// out), so it is looked at again at `sound_check`.
    sound_live: bool,
    /// When the user last said how they listen, while the chrome says it.
    listening_ms: Option<i64>,
    /// It has said so by itself since it was started.
    listening_said: bool,
    /// What the wheel has turned the sound and is less than a hundredth.
    sound_turned: f32,
    /// The window has the keyboard focus, as far as it has said.
    focused: bool,
    /// The left and the right Ctrl key are held, as far as the shell has
    /// seen them go down and up.
    ctrl_keys: (bool, bool),
    /// A Ctrl key was down when the mouse lock was let go, and has not
    /// come up since: it is still the page's (SPEC-11.3.7).
    ctrl_from_lock: bool,
    /// The key being handled was made up by the window system, not
    /// pressed or let up by the user ([`Shell::key_synthetic`]).
    synthetic: bool,
    hover: Option<String>,
    /// The shortcut of an empty tab that has the keyboard (Tab).
    welcome: Option<usize>,
    clock_headless: i64,
    started: Instant,
    quit: bool,
    external_opens: Vec<String>,
    /// Processes let go of whose storage answer is still to come.
    retired: VecDeque<Retired>,
    /// Ends the processes let go of, off this thread.
    reaper: process::Reaper,
    /// The find bar, while open.
    find: Option<Find>,
    /// The thread that holds the user's identity (SPEC-G.2.5); `None` in
    /// a client without a user (headless), where nobody is anybody
    /// (SPEC-G.2.8).
    wallet: Option<crate::identity::Wallet>,
    /// The last ticket given to a job of the wallet's.
    id_ticket: u64,
    /// The account panel, while open.
    panel: Option<crate::account::Panel>,
    /// The ID service the user chose, which is what the login form is
    /// filled in with: the one the client was started for
    /// (`VY_ID_SERVICE`), else the one of the last login that went well,
    /// kept across runs, else VyberWeb's own ([`DEFAULT_ID_SERVICE`]).
    /// Never a host a page names (review 0069:4).
    last_service: String,
    /// Keys that went down while the login form was open, or that the
    /// client took for a selection in a letter: their releases are
    /// nobody's, also when the form has closed since (review 0069:12,
    /// SPEC-K.4.3).
    form_keys: Vec<i32>,
    /// What is wrong with the account that is logged in, when its
    /// service gives it no certificate (`Done::Trouble`); else empty.
    id_trouble: String,
    /// The question in the shell's row was out of sight, behind an
    /// address being typed, when last looked at (`watch_row`).
    row_hidden: bool,
    /// The question now shown, by the time it came (`ask_since`), and
    /// where the pointer stood then (`watch_row`).
    ask_seen: (Option<i64>, (f32, f32)),
    /// The last press of the pointer was an answer to a question, and
    /// since then the pointer has not moved, no key has gone to a page
    /// and no other tab has been shown (review 0071:3).
    answering: bool,
    /// SHA-256 of the letters' texts the window has put in the clipboard
    /// (`msg_copy`), newest last: given to no page (beslut 40). In memory
    /// only.
    copied_letters: std::collections::VecDeque<[u8; 32]>,
    /// The tab where, and when, the window last held back such a letter
    /// that the user pasted, or copied the user's selection in a letter,
    /// and the words the row says of it (`chrome::WITHHELD`, `COPIED`).
    withheld_ms: Option<(TabId, i64, [&'static str; 2])>,
    /// When and where a click shut the account panel.
    panel_shut: Option<(i64, (f32, f32))>,
    /// The devtools panel, while open.
    devtools: Option<Devtools>,
    /// Live reload of localhost pages (devtools "Studio"), and when the
    /// next check is due on the shell's clock.
    live_reload: bool,
    next_live_check: i64,
    /// The compilation cache, when there is one (SPEC-13.1.4).
    code_cache: Option<CodeCache>,
    /// How long a page may take to load before its tab's process is ended
    /// ([`LOAD_DEADLINE`] in a window, none headless; SPEC-9.3.10).
    load_deadline: Option<Duration>,
    /// What a tab's process may use over its page's `memory_max`
    /// (`sandbox::MEMORY_HEADROOM` but in tests; SPEC-9.3.10).
    memory_headroom: usize,
    /// The next page's process is a stand-in that never answers.
    #[cfg(test)]
    stall_next: bool,
}

impl Shell {
    /// A shell with a window of `width` × `height` logical pixels at `scale`.
    pub fn new(config: Config, width: f32, height: f32, scale: f32) -> std::io::Result<Self> {
        let (inbox_tx, inbox_rx) = std::sync::mpsc::channel();
        let waker = config.waker.clone();
        let report_tx = inbox_tx.clone();
        let loader = page::start_loader(config.data_dir.join("cache"), move |done| {
            let _ = report_tx.send(Incoming::Load(done));
            waker.wake();
        })?;
        let grants = if config.headless {
            GrantStore::in_memory()
        } else {
            storage::sweep(&config.data_dir.join("storage"));
            GrantStore::open(&config.data_dir.join("grants.txt"))
        };
        let mut chrome_text = TextEngine::new();
        let styles = Styles::register(&mut chrome_text);
        // Kept code is native code for whoever deserializes it, and only
        // a sandboxed tab process may (SPEC-9.4.2, granskning 0014:2): a
        // shell whose tabs are threads of this process has no cache.
        let code_cache = config
            .exe
            .as_ref()
            .and(config.code_cache.as_deref())
            .and_then(CodeCache::open);
        // A sound device only where there is a window (SPEC-F.2.7).
        let device = !config.headless;
        // A window's loads have a deadline; headless tools wait (SPEC-9.3.10).
        let load_deadline = (!config.headless).then_some(LOAD_DEADLINE);
        let mut shell = Self {
            config,
            inbox_rx,
            inbox_tx,
            loader,
            grants,
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            address: AddressField::new(),
            width: width.max(1.0),
            height: height.max(1.0),
            scale: if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            },
            chrome_text,
            styles,
            layout: Layout::default(),
            frame: RgbaImage::new(1, 1),
            frame_dirty: true,
            compose_again: false,
            frame_plain: None,
            frame_serial: 0,
            page_layer: false,
            light_layers: false,
            layer_drawer: None,
            layer_said: [false; 4],
            layer_charge: None,
            layer: None,
            raster_line: None,
            pace: crate::pace::Meter::default(),
            screen_mhz: None,
            chrome_cache: None,
            pointer: (-1.0, -1.0),
            in_page: false,
            buttons: 0,
            modifiers: 0,
            lock: None,
            fullscreen: false,
            was_bare: false,
            lock_told: false,
            lock_delta: (0.0, 0.0),
            pad: PadFor::default(),
            escape_held: false,
            audio: crate::audio::Audio::new(device),
            sound_shown: None,
            sound_check: 0,
            close_armed: None,
            synthetic: false,
            sound_last: None,
            sound_live: false,
            listening_ms: None,
            listening_said: false,
            sound_turned: 0.0,
            focused: true,
            ctrl_keys: (false, false),
            ctrl_from_lock: false,
            hover: None,
            welcome: None,
            clock_headless: 0,
            started: Instant::now(),
            quit: false,
            external_opens: Vec::new(),
            retired: VecDeque::new(),
            reaper: process::Reaper::new()?,
            find: None,
            wallet: None,
            id_ticket: 0,
            form_keys: Vec::new(),
            id_trouble: String::new(),
            row_hidden: false,
            ask_seen: (None, (0.0, 0.0)),
            answering: false,
            copied_letters: std::collections::VecDeque::new(),
            withheld_ms: None,
            panel_shut: None,
            panel: None,
            last_service: String::new(),
            devtools: None,
            live_reload: false,
            next_live_check: 0,
            code_cache,
            load_deadline,
            memory_headroom: crate::sandbox::MEMORY_HEADROOM,
            #[cfg(test)]
            stall_next: false,
        };
        // The user's identity: only where there is a user (SPEC-G.2.8).
        if !shell.config.headless {
            // The one the client was started for, by whoever started it,
            // else the one of the last login.
            let kept = shell.config.data_dir.join(ID_SERVICE_FILE);
            let named = std::env::var("VY_ID_SERVICE")
                .ok()
                .or_else(|| std::fs::read_to_string(kept).ok());
            shell.last_service = chosen_service(named);
            let kept = std::fs::read_to_string(shell.config.data_dir.join(LISTENING_FILE));
            shell.audio.with(|m| {
                m.choose_listening(kept.ok().and_then(|said| Listening::named(said.trim())));
            });
            let keep = vy_id::keep::Keep::at(shell.config.data_dir.join("identity"));
            shell.start_wallet(
                keep,
                Box::new(|host| Box::new(crate::identity::Http::to(host))),
                crate::identity::system_clock(),
            );
        }
        shell.relayout();
        Ok(shell)
    }

    /// The inbox, for a driver that blocks on it.
    pub fn inbox(&self) -> &Receiver<Incoming> {
        &self.inbox_rx
    }

    /// Handle every message waiting in the inbox.
    pub fn drain(&mut self) {
        while let Ok(m) = self.inbox_rx.try_recv() {
            self.handle(m);
        }
    }

    /// The clock the tabs see (SPEC-5.2.11): fixed steps headless, the
    /// monotonic clock in a window.
    pub fn now_ms(&self) -> i64 {
        if self.config.headless {
            self.clock_headless
        } else {
            self.started.elapsed().as_millis() as i64
        }
    }

    /// Move the headless clock forward by `ms` (it never goes back,
    /// SPEC-5.2.11); a window's clock is the monotonic one and is not
    /// moved. For tests and drivers that need time to pass without a
    /// tick: the gesture window and the arming of the question.
    pub fn advance_clock(&mut self, ms: i64) {
        if self.config.headless {
            self.clock_headless += ms.max(0);
        }
    }

    /// True when the last tab was closed.
    pub fn quit(&self) -> bool {
        self.quit
    }

    /// The window title.
    pub fn title(&self) -> String {
        match self.tabs.get(self.active) {
            Some(t) if !t.title.is_empty() => format!("{} – VyberWeb", t.title),
            Some(t) if !t.display.is_empty() => format!("{} – VyberWeb", t.display),
            _ => "VyberWeb".into(),
        }
    }

    /// `https://` addresses handed to the opener so far, in order.
    pub fn external_opens(&self) -> &[String] {
        &self.external_opens
    }

    /// The clipboard's text (SPEC-5.2.12), as the last page, copy or
    /// address bar left it; `None` when empty.
    pub fn clipboard_text(&mut self) -> Option<String> {
        self.config.clipboard.read()
    }

    /// Replace the clipboard's text, as another program would.
    pub fn set_clipboard_text(&mut self, text: &str) {
        self.config.clipboard.write(text);
    }

    /// The active tab's id.
    pub fn active_tab(&self) -> Option<TabId> {
        self.tabs.get(self.active).map(|t| t.id)
    }

    /// The tabs' ids in strip order.
    pub fn tab_ids(&self) -> Vec<TabId> {
        self.tabs.iter().map(|t| t.id).collect()
    }

    /// The process id of a tab's process, when it has one (SPEC-9.1.1).
    pub fn tab_pid(&self, id: TabId) -> Option<u32> {
        self.tab(id)
            .and_then(|t| t.conn.as_ref())
            .and_then(|c| c.pid())
    }

    /// Kill a tab's process outright (crash containment tests, SPEC-11.2.2).
    pub fn kill_tab_process(&mut self, id: TabId) {
        if let Some(c) = self.tab_mut(id).and_then(|t| t.conn.as_mut()) {
            c.kill();
        }
    }

    /// The OS sandbox of a tab's process as the shell knows it
    /// (SPEC-9.1.3): `None` before the process reported and for a
    /// thread-backed tab.
    pub fn tab_sandbox(&self, id: TabId) -> Option<crate::sandbox::Report> {
        self.tab(id).and_then(|t| t.sandbox.clone())
    }

    /// How tab `id`'s process got the compiled module of its page, as it
    /// reported before the page ran (SPEC-13.1.4): true when it took it
    /// from the code the cache offered, false when it compiled, and the
    /// microseconds that took. `None` when the cache is off for the load
    /// or nothing has been reported.
    pub fn tab_code(&self, id: TabId) -> Option<(bool, u32)> {
        self.tab(id)
            .and_then(|t| t.code.as_ref())
            .and_then(|c| c.reported)
    }

    /// The compilation cache, when the shell has one.
    pub fn code_cache(&self) -> Option<&CodeCache> {
        self.code_cache.as_ref()
    }

    /// A tab's state, for tests and the status line.
    pub fn tab_status(&self, id: TabId) -> String {
        match self.tab(id).map(|t| &t.state) {
            None => "no such tab".into(),
            Some(State::Empty) => "empty".into(),
            Some(State::Loading) => "loading".into(),
            Some(State::Running) => "running".into(),
            Some(State::Failed(e)) => format!("failed: {}", e.title()),
            Some(State::Rejected(r)) => format!("rejected: {r}"),
            Some(State::Stopped(r)) => format!("stopped: {r}"),
            Some(State::Gone(r)) => format!("gone: {r}"),
        }
    }

    /// A tab's navigation count: the generation its current process belongs to.
    pub fn tab_generation(&self, id: TabId) -> u64 {
        self.tab(id).map_or(0, |t| t.generation)
    }

    /// Frames a tab has received since its page loaded.
    pub fn tab_frames(&self, id: TabId) -> u64 {
        self.tab(id).map_or(0, |t| t.frames)
    }

    /// True when a tab's page cannot produce anything more: it failed to
    /// load, was rejected, stopped, or its process is gone.
    pub fn tab_terminal(&self, id: TabId) -> bool {
        self.tab(id).is_some_and(|t| {
            matches!(
                t.state,
                State::Failed(_) | State::Rejected(_) | State::Stopped(_) | State::Gone(_)
            )
        })
    }

    /// A tab's capability badges: name and granted (SPEC-9.2.1).
    pub fn tab_badges(&self, id: TabId) -> Vec<(&'static str, bool)> {
        self.tab(id).map(Tab::badges).unwrap_or_default()
    }

    /// The capability the active tab is asking about, if any.
    pub fn pending_ask(&self) -> Option<&'static str> {
        self.tabs
            .get(self.active)
            .and_then(|t| t.asks.front().copied())
    }

    /// The question asked about the active tab's page now, as one
    /// sentence: about a capability, about who the user is, or whether
    /// to clear the page's storage.
    pub fn question(&self) -> Option<String> {
        self.tabs
            .get(self.active)
            .and_then(Tab::question)
            .map(|q| q.question())
    }

    /// The active tab's log lines.
    pub fn tab_logs(&self, id: TabId) -> Vec<String> {
        self.tab(id)
            .map(|t| t.logs.iter().map(|(_, l)| l.clone()).collect())
            .unwrap_or_default()
    }

    /// The ids of the models living in a tab's main-process copy (tests).
    #[cfg(test)]
    pub(crate) fn tab_models(&self, id: TabId) -> Vec<u32> {
        self.tab(id)
            .map(|t| t.images.models.ids().collect())
            .unwrap_or_default()
    }

    /// The links the active tab registered (SPEC-5.2.10).
    pub fn tab_links(&self, id: TabId) -> Vec<Link> {
        self.tab(id).map(|t| t.links.clone()).unwrap_or_default()
    }

    /// A tab's semantic tree as last sent (SPEC-10.1.1).
    pub fn tab_semantic(&self, id: TabId) -> Vec<SemNode> {
        self.tab(id).map(|t| t.sem.clone()).unwrap_or_default()
    }

    /// A tab's last display list, as the page made it (appendix C).
    pub fn tab_display_list(&self, id: TabId) -> Vec<u8> {
        self.tab(id)
            .map(|t| t.display_list.clone())
            .unwrap_or_default()
    }

    /// The semantic node holding keyboard focus in a tab (SPEC-10.3.1).
    pub fn tab_focus(&self, id: TabId) -> Option<i32> {
        self.tab(id).and_then(|t| t.focus)
    }

    /// True when a tab is hidden (not active, or under its `min_size`).
    pub fn tab_hidden(&self, id: TabId) -> bool {
        self.tab(id).is_some_and(|t| t.hidden)
    }

    /// The address field, for tests.
    pub fn address(&self) -> &AddressField {
        &self.address
    }

    /// The layout of the chrome as last drawn.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Whether the window is to be in full screen (SPEC-11.3.9).
    pub fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// In full screen, with the mouse locked and nothing of the shell's
    /// open: the rows give way to the page (SPEC-11.3.9).
    fn bare_now(&self) -> bool {
        self.fullscreen
            && self.lock.is_some()
            && self.panel.is_none()
            && self.find.is_none()
            && self.devtools.is_none()
            && !self.address.focused()
            && !self.close_again_shown()
            && self
                .tabs
                .get(self.active)
                .is_some_and(|t| t.question().is_none() && !brev::typing(t))
    }

    /// To full screen, or back: the user's F11 and button, never a page's
    /// (SPEC-11.3.9).
    pub fn toggle_fullscreen(&mut self) {
        self.fullscreen = !self.fullscreen;
        self.frame_dirty = true;
    }

    /// The active tab's font scale.
    pub fn zoom(&self) -> f32 {
        self.tabs.get(self.active).map_or(1.0, |t| t.zoom)
    }

    /// True while the active tab animates (asked for another frame).
    pub fn animating(&self) -> bool {
        self.tabs
            .get(self.active)
            .is_some_and(|t| t.running() && t.wants_more && !t.hidden)
    }

    /// True when a tick is pending or due in the active tab: a driver
    /// should keep ticking.
    pub fn wants_tick(&self) -> bool {
        self.tabs
            .get(self.active)
            .is_some_and(|t| t.running() && !t.hidden && (t.tick_due || t.wants_more))
    }

    /// True when the active tab waits for the answer to a tick.
    pub fn tick_pending(&self) -> bool {
        self.tabs.get(self.active).is_some_and(|t| t.tick_pending)
    }

    /// The cursor to show at the pointer.
    pub fn cursor(&self) -> Cursor {
        let (px, py) = self.pointer;
        if self.hover.is_some() {
            Cursor::Hand
        } else if (self.layout.address.contains(px, py)
            && self.layout.dialog.is_none()
            && self.layout.panel.is_none())
            || self.layout.find_field.is_some_and(|f| f.contains(px, py))
            || (self.layout.panel.is_some()
                && self
                    .layout
                    .panel_parts
                    .fields
                    .iter()
                    .any(|f| f.contains(px, py)))
        {
            Cursor::Text
        } else {
            Cursor::Arrow
        }
    }

    /// Where the IME should compose, in logical window pixels: the
    /// address field, or the page's `ime_begin` rectangle.
    pub fn ime_area(&self) -> Option<Rect> {
        if self.address.focused() {
            return Some(self.layout.address);
        }
        if self.find_focused() {
            return self.layout.find_field;
        }
        // A field of the login form: the keys are the shell's there, and
        // so is where they compose. Not the password: an input method
        // shows what is typed in a window of its own, so there is none
        // there. And no page composes while the form is open.
        if let Some(form) = self.panel.as_ref().and_then(|p| p.form.as_ref()) {
            let field = form
                .focus
                .filter(|f| *f != crate::account::Field::Password)?;
            let at = crate::account::Field::ALL
                .iter()
                .position(|f| *f == field)?;
            return Some(self.layout.panel_parts.fields[at]);
        }
        let tab = self.tabs.get(self.active)?;
        let (x, y, w, h) = tab.ime?;
        let page = self.layout.page;
        Some(Rect::new(
            page.x + x * tab.zoom,
            page.y + y * tab.zoom,
            w * tab.zoom,
            h * tab.zoom,
        ))
    }

    fn tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    fn tab_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn index_of(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    // ---- tabs ----------------------------------------------------------

    /// Open a tab, loading `source` in it when given, and make it active.
    pub fn open_tab(&mut self, source: Option<Source>) -> TabId {
        let id = self.next_id;
        self.next_id += 1;
        // Headless runs (screenshots, the conformance suite) draw with the
        // reference; the window with the fast path, which says so in the
        // tab's log (devtools).
        let raster = if self.config.headless {
            RasterPath::Reference
        } else {
            RasterPath::Fast
        };
        let mut tab = Tab::new(id, raster);
        if raster == RasterPath::Fast {
            let line = self
                .raster_line
                .clone()
                .unwrap_or_else(|| tab.raster.describe());
            tab.log(format!("[host] {line}"));
        }
        self.tabs.push(tab);
        let index = self.tabs.len() - 1;
        self.activate(index);
        if let Some(s) = source {
            self.navigate_tab(id, s, true);
        }
        id
    }

    /// Open a tab with a page that is already in hand (a package another
    /// part of the client fetched and judged), skipping the loader.
    pub fn open_tab_loaded(&mut self, page: LoadedPage) -> TabId {
        let id = self.open_tab(None);
        if let Some(tab) = find_tab(&mut self.tabs, id) {
            tab.generation += 1;
            tab.history.push(&page.display);
            tab.source = Some(Source::File {
                path: PathBuf::from(&page.display),
                draft: None,
            });
            tab.state = State::Loading;
        }
        self.start_page(id, page);
        id
    }

    /// Whether a Ctrl key is held, as far as the shell knows: by the
    /// modifiers of the last key, or a Ctrl key seen to go down and not
    /// up. (When the window loses the focus the window system first says
    /// the modifiers are none, before the focus is gone; the keys seen
    /// still say the user's hand is on Ctrl.)
    fn ctrl_held(&self) -> bool {
        self.modifiers & modifier::CTRL != 0 || self.ctrl_keys.0 || self.ctrl_keys.1
    }

    /// A key the window system made up rather than the user pressed or
    /// let up: winit's releases of every held key when the window loses
    /// the focus and presses when it gains it, and the window's own
    /// releases for the page (SPEC-5.2.6). The page is told as of any
    /// key, but the shell makes no command of it, and it leaves the
    /// shell's knowledge of the Ctrl keys and of the modifiers as it was:
    /// a Ctrl the user held through a moment without the focus is still
    /// the page's when the focus comes back (SPEC-11.3.7; granskning
    /// 0056, fynd 2).
    pub fn key_synthetic(&mut self, code: i32, down: bool, modifiers: i32) -> bool {
        self.synthetic = true;
        let consumed = self.key(code, down, modifiers, false);
        self.synthetic = false;
        consumed
    }

    /// Whether a Ctrl+W for tab `id` waits for a second one instead of
    /// closing it: the first on a tab whose page has held the mouse lock
    /// since it was loaded (SPEC-11.3.7). A game that lost the lock
    /// without its player noticing (a menu of its own, the window's focus
    /// gone a moment) would otherwise be closed under the fingers on
    /// Ctrl, D and W, and with the last tab the whole client.
    fn close_asks_again(&mut self, id: TabId) -> bool {
        if !self.tab(id).is_some_and(|t| t.held_lock) {
            return false;
        }
        let now = self.now_ms();
        match self.close_armed {
            Some((armed, at)) if armed == id && now - at <= CLOSE_AGAIN_MS => {
                self.close_armed = None;
                false
            }
            _ => {
                self.close_armed = Some((id, now));
                self.frame_dirty = true;
                true
            }
        }
    }

    /// Whether the address field says that Ctrl+W again closes the shown
    /// tab.
    pub fn close_again_shown(&self) -> bool {
        let shown = self.tabs.get(self.active).map(|t| t.id);
        self.close_armed
            .is_some_and(|(id, at)| Some(id) == shown && self.now_ms() - at <= CLOSE_AGAIN_MS)
    }

    /// Close a tab; closing the last one quits.
    pub fn close_tab(&mut self, id: TabId) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        self.drop_lock(id);
        // A tab that is closed is no longer one the user has silenced.
        self.audio.with(|m| {
            m.set_muted(u64::from(id), false);
            m.set_volume(u64::from(id), 100);
        });
        let mut tab = self.tabs.remove(index);
        retire_process(&mut tab, &mut self.retired, &self.reaper, grace_deadline());
        self.unpark();
        self.loader.close_tab(id);
        if self.tabs.is_empty() {
            self.quit = true;
            self.frame_dirty = true;
            return;
        }
        let next = index.min(self.tabs.len() - 1);
        self.active = usize::MAX;
        self.activate(next);
    }

    /// Make the tab at `index` active: the old one is hidden, the new one
    /// shown (SPEC-6.2.1).
    fn activate(&mut self, index: usize) {
        if index >= self.tabs.len() || index == self.active {
            return;
        }
        let now = self.now_ms();
        if let Some(old) = self.tabs.get_mut(self.active) {
            if old.running() && !old.hidden {
                old.hidden = true;
                old.send(&ToTab::Visibility {
                    visible: false,
                    clock_ms: now,
                });
            }
        }
        self.active = index;
        self.answering = false;
        // A question the tab has pending appears now, with the tab.
        self.tabs[index].ask_shown(now);
        let display = self.tabs[index].display.clone();
        self.address.set_committed(&display);
        self.address.blur();
        self.hover = None;
        self.welcome = None;
        self.relayout();
        self.show_active();
        self.refresh_find();
        self.frame_dirty = true;
        // Another tab is shown: what the old one played falls silent
        // (SPEC-F.2.6).
        self.hear();
        self.mark_sound();
    }

    /// Send the active tab its size if it changed and show it unless the
    /// window is under its `min_size` (SPEC-8.3.1).
    fn show_active(&mut self) {
        let page = self.layout.page;
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        if !tab.running() {
            return;
        }
        let want_size = page_size(page, tab.zoom, self.scale);
        if tab.sent_size != want_size {
            tab.sent_size = want_size;
            tab.rendered = None;
            tab.send(&ToTab::Resize {
                width: want_size.0,
                height: want_size.1,
                scale: want_size.2,
            });
            // A window change gets a frame (SPEC-6.2.1): without a tick
            // the page kept its old layout until the next input.
            tab.tick_due = true;
        }
        let under = tab
            .manifest
            .as_ref()
            .is_some_and(|m| m.needs_fallback(false, want_size.0, want_size.1));
        tab.under_min = under;
        let now = if self.config.headless {
            self.clock_headless
        } else {
            self.started.elapsed().as_millis() as i64
        };
        if under {
            if !tab.hidden {
                tab.hidden = true;
                tab.send(&ToTab::Visibility {
                    visible: false,
                    clock_ms: now,
                });
            }
        } else if tab.hidden {
            tab.hidden = false;
            tab.send(&ToTab::Visibility {
                visible: true,
                clock_ms: now,
            });
            tab.tick_due = true;
        }
    }

    /// Ctrl+Tab / Ctrl+Shift+Tab.
    pub fn switch_tab(&mut self, forward: bool) {
        if self.tabs.len() < 2 {
            return;
        }
        let n = self.tabs.len();
        let next = if forward {
            (self.active + 1) % n
        } else {
            (self.active + n - 1) % n
        };
        self.activate(next);
    }

    // ---- navigation ----------------------------------------------------

    /// What the user typed in the address bar: an `https://` address
    /// opens externally (SPEC-2.1.7), a `vy://` address or a file path
    /// loads in the active tab, anything else is shown as an error.
    pub fn navigate(&mut self, text: &str) {
        let text = text.trim();
        if is_external(text) {
            self.open_external(text);
            return;
        }
        let Some(id) = self.active_tab() else {
            return;
        };
        match Source::parse(text) {
            Ok(source) => self.navigate_tab(id, source, true),
            Err(e) => {
                self.fail(id, LoadError::Fetch(e));
            }
        }
    }

    /// Load `source` in tab `id`, pushing or replacing its history entry.
    pub fn navigate_tab(&mut self, id: TabId, source: Source, push: bool) {
        self.drop_lock(id);
        let generation;
        {
            let Some(tab) = find_tab(&mut self.tabs, id) else {
                return;
            };
            retire_process(tab, &mut self.retired, &self.reaper, grace_deadline());
            // The box goes with the page, and the keys it had wait for the
            // user (SPEC-K.4.1; granskning 0135, fynd 4).
            tab.keys_kept |= brev::typing(tab);
            tab.sealed = None;
            // The last page's load clock goes with its process (granskning 0131:2).
            tab.load_sent = None;
            tab.load_stop = None;
            tab.generation += 1;
            generation = tab.generation;
            let display = source.display();
            if push {
                tab.history.push(&display);
            } else {
                tab.history.replace(&display);
            }
            tab.display = display;
            tab.source = Some(source.clone());
            tab.origin = source.origin();
            tab.manifest = None;
            tab.title = String::new();
            tab.state = State::Loading;
            tab.trusted = false;
            tab.grant_scope = None;
            tab.grantable.clear();
            tab.unconfirmed = false;
            tab.restriction = None;
            tab.caps.clear();
            tab.asks.clear();
            tab.net_origins.clear();
            tab.storage_quota_bytes = 0;
            tab.held_lock = false;
            tab.net_window.new_page();
            tab.text = TextEngine::new();
            tab.images = ImageCache::empty(0);
            tab.display_list.clear();
            tab.rendered = None;
            tab.links.clear();
            tab.sem.clear();
            tab.has_tree = None;
            tab.layer_left_out = None;
            tab.layer_left_out_logged = false;
            tab.loaded = false;
            tab.started = false;
            tab.tick_pending = false;
            tab.wants_more = false;
            tab.tick_due = false;
            tab.frames = 0;
            tab.sent_size = (0, 0, 0.0);
            tab.ime = None;
            tab.hidden = false;
            tab.under_min = false;
            tab.pressed_link = None;
            tab.gesture_ms = None;
            tab.ask_since = None;
            tab.clear_ask = false;
            tab.copy_gesture_ms = None;
            tab.clipboard_sent = None;
            tab.focus = None;
            tab.selection.clear();
            tab.selection_rects = None;
            tab.replay = None;
            tab.live_version = None;
            tab.check_pending = false;
            tab.sandbox = None;
            tab.parked = None;
            tab.code = None;
        }
        self.unpark();
        if Some(id) == self.active_tab() {
            let display = self.tab(id).map(|t| t.display.clone()).unwrap_or_default();
            self.address.set_committed(&display);
            self.hover = None;
        }
        self.loader.send(Job::Page {
            tab: id,
            generation,
            source,
        });
        self.frame_dirty = true;
    }

    /// Alt+Left.
    pub fn back(&mut self) {
        let Some(id) = self.active_tab() else {
            return;
        };
        let target = self
            .tab_mut(id)
            .and_then(|t| t.history.back().map(str::to_string));
        if let Some(address) = target {
            if let Ok(source) = Source::parse(&address) {
                self.navigate_tab(id, source, false);
            }
        }
    }

    /// Alt+Right.
    pub fn forward(&mut self) {
        let Some(id) = self.active_tab() else {
            return;
        };
        let target = self
            .tab_mut(id)
            .and_then(|t| t.history.forward().map(str::to_string));
        if let Some(address) = target {
            if let Ok(source) = Source::parse(&address) {
                self.navigate_tab(id, source, false);
            }
        }
    }

    /// F5.
    pub fn reload(&mut self) {
        let Some(id) = self.active_tab() else {
            return;
        };
        if let Some(source) = self.tab(id).and_then(|t| t.source.clone()) {
            self.navigate_tab(id, source, false);
        }
    }

    /// Open `url` in the system browser (SPEC-2.1.7) because the user
    /// asked for it in the chrome: the address bar or an error view.
    fn open_external(&mut self, url: &str) {
        match self.config.opener.open(url) {
            Ok(()) => self.external_opens.push(url.to_string()),
            Err(e) => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    tab.log(format!("[host] could not open {url}: {e}"));
                }
            }
        }
    }

    /// Open `url` in the system browser on behalf of tab `id`'s page: its
    /// `navigate` (SPEC-5.2.10) or a link it registered. Only on a user
    /// gesture in that tab within `GESTURE_WINDOW_MS`, and once per
    /// gesture; otherwise the request is dropped and logged with the
    /// address. A hidden tab gets no events, so it never has a gesture,
    /// and a thousand `navigate` calls on one click open one window.
    fn open_external_for(&mut self, id: TabId, url: &str) {
        let now = self.now_ms();
        let Some(tab) = find_tab(&mut self.tabs, id) else {
            return;
        };
        if tab.take_gesture(now) {
            self.open_external(url);
        } else {
            tab.log(format!(
                "[host info] not opened: {url} (no user gesture in the tab within {GESTURE_WINDOW_MS} ms, or the gesture already opened an address)"
            ));
        }
    }

    fn fail(&mut self, id: TabId, error: LoadError) {
        if let Some(tab) = self.tab_mut(id) {
            tab.state = State::Failed(error);
            tab.loaded = false;
        }
        self.frame_dirty = true;
    }

    // ---- inbox ---------------------------------------------------------

    /// Handle one message from the inbox.
    pub fn handle(&mut self, incoming: Incoming) {
        // A message from a process the tab has moved on from (or from a
        // closed tab) is dropped, except the storage answer to its
        // shutdown, which is saved for the page it belonged to.
        let incoming = match incoming {
            Incoming::Tab(id, generation, inbound)
                if self.tab(id).is_none_or(|t| t.generation != generation) =>
            {
                self.retired_message(id, generation, inbound);
                return;
            }
            other => other,
        };
        match incoming {
            Incoming::Wallet(done) => self.wallet_said(done),
            Incoming::Tab(id, _, Inbound::Message(m)) => self.tab_message(id, m),
            Incoming::Tab(id, _, Inbound::Gone { error }) => {
                let active = Some(id) == self.active_tab();
                // Its page is gone with it: what it played falls silent
                // and its sounds are let go (SPEC-F.2.6).
                self.forget_sounds(id);
                self.mark_sound();
                // And what it asked about who the user is: no question
                // outlives its page (SPEC-G.2.3; review 0069:13).
                self.drop_identity(id);
                self.relayout();
                if let Some(tab) = find_tab(&mut self.tabs, id) {
                    let status = tab
                        .conn
                        .as_mut()
                        .and_then(|c| c.exit_status(std::time::Duration::from_millis(200)));
                    if !matches!(
                        tab.state,
                        State::Loading | State::Running | State::Stopped(_)
                    ) {
                        return;
                    }
                    if tab.replay.is_some() {
                        tab.conn = None;
                        tab.loaded = false;
                        tab.tick_pending = false;
                        tab.wants_more = false;
                        if tab.state == State::Running {
                            // The recording ended: the last frame stays.
                            tab.title = format!("Uppspelning klar: {}", tab.display);
                        } else {
                            tab.state = State::Stopped(
                                "Inspelningen tog slut innan sidan laddats: filen är ofullständig eller ingen inspelning."
                                    .into(),
                            );
                        }
                        self.frame_dirty = true;
                        return;
                    }
                    // A process that died with cached code in it, or
                    // before it said whether it took the code offered:
                    // that entry is not offered again.
                    if let (Some(cache), Some(code)) = (&self.code_cache, &tab.code) {
                        if code.pending.offered() && code.reported.is_none_or(|(cached, _)| cached)
                        {
                            cache.forget(&code.pending);
                        }
                    }
                    let reason = match (error, status) {
                        (Some(e), _) => format!("Flikprocessen försvann: {e}"),
                        (None, Some(s)) => format!("Flikprocessen avslutades ({s})."),
                        (None, None) => "Flikprocessen avslutades.".into(),
                    };
                    let loading = tab.load_sent.take().is_some();
                    tab.conn = None;
                    tab.loaded = false;
                    tab.tick_pending = false;
                    tab.wants_more = false;
                    tab.state = match tab.load_stop.take() {
                        // The shell ended it: why it did (SPEC-9.3.10).
                        Some(why) => State::Stopped(why),
                        // It ended while its page loaded: on Linux an
                        // allocation over RLIMIT_DATA ends it so.
                        None if loading => State::Gone(format!("{reason} {ENDED_LOADING}")),
                        None => State::Gone(reason),
                    };
                }
                if active {
                    self.hover = None;
                }
                self.frame_dirty = true;
            }
            Incoming::Load(Done::Page {
                tab,
                generation,
                result,
            }) => {
                if self.tab(tab).is_some_and(|t| t.generation == generation) {
                    match *result {
                        Ok(page) => self.start_page(tab, page),
                        Err(e) => self.fail(tab, e),
                    }
                }
            }
            Incoming::Load(Done::Check {
                tab,
                generation,
                result,
            }) => self.live_checked(tab, generation, result),
            Incoming::Load(Done::Request {
                tab,
                generation,
                id,
                status,
                body,
            }) => {
                let now = self.now_ms();
                if let Some(t) = find_tab(&mut self.tabs, tab) {
                    if t.generation == generation && t.running() {
                        // The response counts against the same window as
                        // the request (SPEC-9.3.1: 256 MB/min in all); one
                        // that does not fit is E_RATE without its body.
                        if t.net_window.complete(now, body.len() as u64) {
                            t.send(&ToTab::FetchResponse { id, status, body });
                        } else {
                            t.log(format!(
                                "[host] fetch {id}: E_RATE (response of {} bytes over the minute's network budget)",
                                body.len()
                            ));
                            t.send(&ToTab::FetchResponse {
                                id,
                                status: vy_abi::err::E_RATE,
                                body: Vec::new(),
                            });
                        }
                        t.tick_due = true;
                    }
                }
            }
        }
    }

    /// A loaded page: decide its grants, start its process and load it.
    /// While a process let go of for the same origin has not answered with
    /// its storage, the page waits (see [`Shell::unpark`]): it would start
    /// with what was saved before (SPEC-5.2.9).
    fn start_page(&mut self, id: TabId, page: LoadedPage) {
        if self.awaits_storage(page.origin.as_deref()) {
            if let Some(tab) = find_tab(&mut self.tabs, id) {
                tab.parked = Some(Box::new(page));
            }
            return;
        }
        // Where answers about this page are kept, and what the user may
        // grant it: everything it requests when it is trusted; `net` to
        // its own origin, under its origin and key, when SPEC-7.4.7
        // covers it; nothing for any other page in restricted mode
        // (SPEC-7.4.3).
        let (grant_scope, grantable): (Option<String>, Vec<&'static str>) = match (
            page.origin.as_deref(),
            page.trusted,
            page.unconfirmed.as_deref(),
        ) {
            (Some(o), true, _) => (
                Some(o.to_string()),
                page.verdicts.iter().map(|(name, _)| *name).collect(),
            ),
            (Some(o), false, Some(key_id)) => (
                Some(crate::grants::unconfirmed_scope(o, key_id)),
                page.verdicts
                    .iter()
                    .filter(|(_, g)| *g == vy_manifest::Grant::Ask)
                    .map(|(name, _)| *name)
                    .collect(),
            ),
            _ => (None, Vec::new()),
        };
        let resolved: Vec<Resolved> = match grant_scope.as_deref() {
            Some(scope) => self.grants.resolve(scope, &page.verdicts),
            None => Vec::new(),
        };
        // Nothing outside what may be granted is, whatever is on file.
        let resolved: Vec<Resolved> = page
            .verdicts
            .iter()
            .map(|(name, _)| {
                match resolved
                    .iter()
                    .find(|r| r.name == *name && grantable.contains(name))
                {
                    Some(r) => *r,
                    None => Resolved {
                        name,
                        granted: false,
                        ask: false,
                    },
                }
            })
            .collect();
        let stored = match &page.origin {
            Some(o) if !self.config.headless => {
                storage::load(&self.config.data_dir.join("storage"), o)
            }
            _ => Vec::new(),
        };
        let page_rect = self.layout.page;
        let scale = self.scale;
        let (clock_ms, random) = if self.config.headless {
            (self.clock_headless, RandomSource::default())
        } else {
            let mut keybytes = [0u8; 32];
            if getrandom::getrandom(&mut keybytes).is_err() {
                // Without OS entropy there is no CSPRNG; the page runs
                // with a clock-derived key rather than not at all.
                let t = self.started.elapsed().as_nanos() as u64;
                keybytes[..8].copy_from_slice(&t.to_le_bytes());
            }
            (
                self.started.elapsed().as_millis() as i64,
                RandomSource::ChaCha20(keybytes),
            )
        };
        let (net_origins, storage_quota_bytes, memory_max_pages, abi_minor) = match &page.manifest {
            Some(m) => (
                m.capabilities
                    .net
                    .as_ref()
                    .map(|n| n.origins.clone())
                    .unwrap_or_default(),
                m.capabilities
                    .storage
                    .as_ref()
                    .map(|s| u64::from(s.quota_kb) * 1024)
                    .unwrap_or(vy_runtime::DEFAULT_STORAGE_QUOTA_BYTES),
                m.memory_max,
                // What the tab process holds the module to (SPEC-4.3.4),
                // and refuses outright when it is newer than the client
                // (SPEC-4.3.3).
                m.abi.minor,
            ),
            None => (
                Vec::new(),
                vy_runtime::DEFAULT_STORAGE_QUOTA_BYTES,
                vy_runtime::DEFAULT_MEMORY_MAX_PAGES,
                // A module opened with no manifest declares nothing: it
                // may use all this client has.
                vy_abi::ABI_MINOR,
            ),
        };
        let generation = self.tab(id).map_or(0, |t| t.generation);
        let record = self.tab(id).and_then(|t| t.record.clone());
        let conn = self.spawn_tab(id, generation, record.as_deref());
        // The compilation cache (SPEC-13.1.4): the key is made here, from
        // the bytes about to be sent. Not under a recording, whose file
        // must hold no machine code and replay the same anywhere; and
        // only for a tab that is a process of its own, since kept code is
        // deserialized where the tab runs (SPEC-9.4.2): a tab on a thread
        // of this process is offered nothing and hands over nothing.
        let offer = match (&self.code_cache, &record, &conn) {
            (Some(cache), None, Ok(c)) if c.is_process() => Some(cache.offer(&page.wasm)),
            _ => None,
        };
        // The tab process's memory follows the page's memory_max
        // (SPEC-9.3.1, SPEC-9.3.10): the Windows job's commit limit,
        // Linux's RLIMIT_DATA; on macOS the shell watches it while the page
        // loads (`watch_loads`).
        let memory_cap = crate::sandbox::memory_cap(memory_max_pages, self.memory_headroom);
        if let Ok(c) = &conn {
            if let Err(e) = c.limit_memory(memory_cap) {
                eprintln!("vy-shell: tab {id}: memory limit not set: {e}");
            }
        }
        let active = Some(id) == self.active_tab();
        let id_state = self.id_state_of(grant_scope.as_deref(), &grantable);
        let msg_state = self.msg_state_of(grant_scope.as_deref(), &grantable);
        // A sealed page seals its origin until the user says otherwise
        // (SPEC-K.2.1, SPEC-9.5.7); its tab is told in the high half.
        let messaging = page
            .manifest
            .as_ref()
            .and_then(|m| m.capabilities.messaging);
        let sealed = messaging.is_some_and(|m| m.sealed);
        let origin = page.origin.as_deref().unwrap_or_default();
        if sealed {
            self.grants.seal(origin);
        }
        let sealing = if sealed {
            0x20
        } else {
            u8::from(self.grants.is_sealed(origin)) << 4
        };
        let Some(tab) = find_tab(&mut self.tabs, id) else {
            return;
        };
        tab.sealed = sealed.then(vy_sealed::Instance::new);
        tab.title = page
            .manifest
            .as_ref()
            .map(|m| m.name.clone())
            .unwrap_or_else(|| page.display.clone());
        tab.trusted = page.trusted;
        tab.unconfirmed = !page.trusted && page.unconfirmed.is_some() && grant_scope.is_some();
        tab.grant_scope = grant_scope;
        tab.grantable = grantable;
        tab.restriction = page.restriction.as_ref().map(page::restriction_reason);
        if let Some(why) = &page.restriction {
            tab.log(format!("[host info] restricted mode: {why}"));
        }
        tab.is_localhost = page.is_localhost;
        tab.net_class = page.net_class;
        tab.net_origins = net_origins
            .iter()
            .filter_map(|o| vy_runtime::origin_of(o))
            .collect();
        tab.storage_quota_bytes = storage_quota_bytes;
        tab.seen = storage::Seen::of(&stored);
        tab.asks = resolved.iter().filter(|r| r.ask).map(|r| r.name).collect();
        // A new page: what the one before asked of identity went with it
        // (SPEC-G.2.3), and what this one may ask is decided anew.
        tab.id_pending = None;
        tab.id_ask = None;
        tab.id_press_ms = None;
        tab.id_times.clear();
        tab.id_state = id_state;
        // And what it asked of Brev (SPEC-J.2.5).
        tab.msg_pending.clear();
        tab.msg_ask = None;
        tab.msg_press_ms = None;
        tab.msg_times.clear();
        tab.msg_state = msg_state;
        tab.ask_shown(clock_ms);
        tab.caps = resolved;
        if let Some(r) = tab.caps.iter_mut().find(|r| r.name == IDENTITY) {
            r.granted = id_state == crate::ipc::ID_ON;
        }
        if let Some(r) = tab.caps.iter_mut().find(|r| r.name == MESSAGING) {
            r.granted = msg_state == crate::ipc::ID_ON;
        }
        tab.images = ImageCache::empty(page.resources.len());
        tab.manifest = page.manifest;
        tab.origin = page.origin;
        tab.display = page.display;
        let want_size = page_size(page_rect, tab.zoom, scale);
        tab.sent_size = want_size;
        // The page's runtime starts with an empty clipboard and is handed
        // the real one before each gesture, when `clipboard` is granted
        // (see `send_page_event`).
        tab.clipboard_sent = Some(Vec::new());
        match conn {
            Ok(conn) => {
                // The files the page may open as sounds: this process's own
                // copy of the package, not the tab process's (SPEC-M.3.9).
                let files = page.resources.iter().map(|(bytes, _)| &bytes[..]);
                let files = (1..).zip(files).filter(|_| abi_minor >= 10);
                let files = crate::audio::files(files);
                self.audio.with(|m| m.set_files(u64::from(id), files));
                let request = LoadRequest {
                    wasm: page.wasm,
                    sha256: page.sha256,
                    abi_minor,
                    memory_max_pages,
                    capabilities: pack_capabilities(tab.capabilities()),
                    resources: page.resources,
                    storage: stored,
                    storage_quota_bytes,
                    net_origins,
                    random,
                    width: want_size.0,
                    height: want_size.1,
                    scale: want_size.2,
                    clock_ms,
                    clipboard: Some(Vec::new()),
                    identity: id_state,
                    messaging: msg_state | sealing,
                };
                tab.code = offer.map(|offer| {
                    let (code, pending) = offer.send();
                    conn.send(&ToTab::CodeCache { code });
                    CodeLoad {
                        pending,
                        reported: None,
                    }
                });
                let mib = (request.wasm.len() >> 20) as u32;
                conn.send(&ToTab::Load(Box::new(request)));
                tab.conn = Some(conn);
                tab.state = State::Loading;
                tab.load_sent = Some(Instant::now());
                tab.load_longer = LOAD_DEADLINE_PER_MIB * mib;
                tab.memory_cap = memory_cap;
                tab.load_stop = None;
                // `vy_init` may store: the load counts as something sent
                // (it goes past `Tab::send`), so a tab that is never
                // ticked, one loaded in the background, is asked too
                // (granskning 0017:1).
                tab.touched.set(true);
                tab.saved_bytes = 0;
                tab.snapshot_asked = false;
            }
            Err(e) => {
                tab.state = State::Gone(format!("Flikprocessen kunde inte startas: {e}"));
            }
        }
        if active {
            let display = tab.display.clone();
            self.address.set_committed(&display);
        }
        self.frame_dirty = true;
    }

    fn tab_message(&mut self, id: TabId, m: ToShell) {
        let active = Some(id) == self.active_tab();
        match m {
            ToShell::Sandbox(report) => self.sandbox_reported(id, Some(report)),
            ToShell::Loaded { .. } if self.tab(id).is_some_and(|t| t.load_stop.is_some()) => {
                // Too late: the shell ended the process at the deadline.
            }
            ToShell::Loaded { ok, error, .. } => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.load_sent = None;
                }
                // From here on the process holds the page's storage.
                if let Some(tab) = self.tab_mut(id).filter(|_| ok) {
                    tab.started = true;
                }
                // A load answered without a report leaves none to come.
                self.sandbox_reported(id, None);
                if let Some(tab) = self.tab_mut(id) {
                    if ok {
                        tab.loaded = true;
                        tab.state = State::Running;
                        tab.tick_due = true;
                    } else if vy_runtime::Error::is_over_budget(&error) {
                        // The module was not rejected: it was loaded and
                        // its `vy_init` ran into the hard limit (granskning
                        // 0013: a page stuck on what it saved itself). That
                        // is a page that stopped, with the ways out the
                        // stopped view offers, not the manifest's fallback.
                        tab.state = State::Stopped(error);
                        tab.loaded = false;
                    } else {
                        // A rejected module shows the fallback when the
                        // manifest has one (SPEC-8.3.1), else the reason.
                        tab.state = State::Rejected(error);
                        tab.loaded = false;
                    }
                }
                if ok && active {
                    self.show_active();
                }
                self.frame_dirty = true;
            }
            ToShell::Frame {
                display_list,
                styles,
                wants_more,
                over_budget,
            } => {
                if let Some(tab) = self.tab_mut(id) {
                    for s in styles {
                        let _ = tab.text.style(s.font, s.size_px, s.weight, s.color);
                    }
                    // The tree comes before its frame, and only when it
                    // changed: a first frame without one is a page without
                    // a tree (SPEC-10.4.1).
                    if tab.has_tree.is_none() {
                        tab.has_tree = Some(false);
                    }
                    tab.display_list = display_list;
                    tab.images.begin_frame();
                    tab.rendered = None;
                    brev::sealed_redraw(tab);
                    tab.wants_more = wants_more;
                    tab.tick_pending = false;
                    tab.frames += 1;
                    if over_budget {
                        tab.log("[host] frame over budget (SPEC-5.3.3)".into());
                    }
                }
                if active {
                    self.frame_dirty = true;
                    self.refresh_find();
                }
            }
            ToShell::Idle => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.tick_pending = false;
                    tab.wants_more = false;
                }
            }
            // No frame now, and the page is ticked on: it rests after its
            // frame budget, or its frame was cut short (SPEC-11.3.10).
            ToShell::Again => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.tick_pending = false;
                    tab.wants_more = true;
                }
            }
            ToShell::Image { id: rid, image } => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.images.set_decoded(rid, image);
                    tab.rendered = None;
                }
            }
            ToShell::ImageDrop { id: rid } => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.images.let_go(rid);
                }
            }
            ToShell::Model { id: model, bytes } => {
                if let Some(tab) = self.tab_mut(id) {
                    if let Err(why) =
                        crate::ipc::accept_model(&mut tab.images.models, model, &bytes)
                    {
                        tab.log(format!("[host] model {model} from the tab refused: {why}"));
                    }
                    tab.rendered = None;
                }
            }
            ToShell::ModelDrop { id: model } => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.images.models.drop_model(model);
                    tab.rendered = None;
                }
            }
            ToShell::Links(links) => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.links = links;
                }
                if active {
                    self.update_hover();
                }
            }
            ToShell::Semantic(nodes) => {
                let had = self.tab(id).and_then(|t| t.has_tree);
                let has = !nodes.is_empty();
                if let Some(tab) = self.tab_mut(id) {
                    tab.has_tree = Some(has);
                    tab.sem = nodes;
                    // A selection whose ends left the tree is gone.
                    let ends = [tab.selection.anchor, tab.selection.focus];
                    if ends
                        .iter()
                        .flatten()
                        .any(|c| !tab.sem.iter().any(|n| n.id == c.id))
                    {
                        tab.selection.clear();
                    }
                }
                if had != Some(has) && active {
                    self.frame_dirty = true;
                }
            }
            ToShell::Log {
                module,
                level,
                message,
            } => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.log(format!(
                        "[{} {}] {message}",
                        if module { "module" } else { "host" },
                        vy_abi::level::name(level)
                    ));
                }
            }
            ToShell::Navigate { url, replace } => {
                // `navigate` takes `vy://` and `https://` only
                // (SPEC-5.2.10); the same rule here, since `Source::parse`
                // also reads a bare path as a local file, which is the
                // user's to open from the address bar, never a tab's.
                if is_external(&url) {
                    self.open_external_for(id, &url);
                } else if let Some(source) = url
                    .starts_with("vy://")
                    .then(|| Source::parse(&url).ok())
                    .flatten()
                {
                    self.navigate_tab(id, source, !replace);
                } else if let Some(tab) = self.tab_mut(id) {
                    tab.log(format!("[host] navigate refused: {url}"));
                }
            }
            ToShell::FetchRequest {
                id: req,
                method,
                url,
                body,
            } => self.fetch_for(id, req, method, url, body),
            // The answer to a suspend, and what the page had stored when
            // the shell asked while it runs (SPEC-9.5.4).
            ToShell::Storage(entries) => self.storage_answer(id, entries, false),
            ToShell::StorageSnapshot(entries) => self.storage_answer(id, entries, true),
            // Nothing to save, and the tab may be asked again.
            ToShell::StorageUnchanged => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.snapshot_asked = false;
                }
            }
            ToShell::Clipboard(bytes) => {
                // The clipboard is written through `clipboard_write`, which
                // needs the capability (SPEC-5.2.12, SPEC-5.3.1) or the
                // user's own copy gesture in that tab, once per gesture
                // (SPEC-8.2.4); the tab process runs page code, so the
                // main process decides again.
                let now = self.now_ms();
                let Some(tab) = find_tab(&mut self.tabs, id) else {
                    return;
                };
                if !tab.capabilities().has(cap::CLIPBOARD) && !tab.take_copy_gesture(now) {
                    tab.log(
                        "[host] clipboard ignored: `clipboard` is not granted and no copy gesture is pending"
                            .into(),
                    );
                    return;
                }
                let text = String::from_utf8_lossy(&bytes).into_owned();
                tab.clipboard_sent = Some(bytes);
                self.config.clipboard.write(&text);
            }
            ToShell::Ime(rect) => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.ime = rect;
                }
            }
            ToShell::PointerLock(on) => self.lock_requested(id, on),
            ToShell::IdRequest {
                id: request,
                challenge,
            } => self.id_requested(id, request, challenge),
            ToShell::MsgRequest {
                id: request,
                kind,
                bytes,
            } => self.msg_requested(id, request, kind, bytes),
            ToShell::Sound(sound) => self.sound(id, sound),
            ToShell::Plays(plays) => self.plays(id, &plays),
            ToShell::Focus(node) => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.focus = node;
                    brev::sealed_redraw(tab);
                }
                self.frame_dirty = true;
            }
            ToShell::Code {
                cached,
                micros,
                code,
            } => self.code_reported(id, cached, micros, code),
            ToShell::Stopped { reason } => {
                self.drop_lock(id);
                if let Some(tab) = self.tab_mut(id) {
                    tab.state = State::Stopped(reason);
                    tab.loaded = false;
                    tab.tick_pending = false;
                    tab.wants_more = false;
                }
                if active {
                    self.hover = None;
                }
                self.frame_dirty = true;
            }
        }
    }

    /// The process for tab `id`'s page: the tab executable, or a thread of
    /// this process when there is none (tests).
    fn spawn_tab(
        &mut self,
        id: TabId,
        generation: u64,
        record: Option<&std::path::Path>,
    ) -> std::io::Result<TabConnection> {
        let forward = self.sink_for(generation);
        #[cfg(test)]
        if std::mem::take(&mut self.stall_next) {
            return process::stalled(id, forward).map(|(conn, _)| conn);
        }
        match &self.config.exe {
            Some(exe) => process::spawn_process(exe, id, forward, record, None),
            None => process::spawn_thread(id, forward),
        }
    }

    /// Tab `id`'s process says how it got the compiled module of its load
    /// (SPEC-13.1.4): from the code the cache offered, or compiled, with
    /// the code to keep. It counts once per load, while the load is
    /// unanswered (no code of the page has run in the process yet), and
    /// only when the main process turned the cache on for that load,
    /// which it does only for a tab in a process of its own; the
    /// key the code is kept under is the one made in [`Shell::start_page`]
    /// from the module bytes sent, never anything in the report
    /// (SPEC-9.4.2).
    fn code_reported(&mut self, id: TabId, cached: bool, micros: u32, code: Vec<u8>) {
        let Some(tab) = find_tab(&mut self.tabs, id) else {
            return;
        };
        let process = tab.conn.as_ref().is_some_and(TabConnection::is_process);
        let pending = match (&self.code_cache, &mut tab.code) {
            (Some(_), Some(load))
                if process && tab.state == State::Loading && load.reported.is_none() =>
            {
                load.reported = Some((cached, micros));
                load.pending.clone()
            }
            _ => {
                tab.log(
                    "[host] compiled code ignored: it counts once per load, before the load is answered, when the compilation cache is on for it"
                        .into(),
                );
                return;
            }
        };
        let Some(cache) = &self.code_cache else {
            return;
        };
        let ms = f64::from(micros) / 1000.0;
        tab.log(match cache.settle(pending, cached, code) {
            Settled::Hit => {
                format!("[host info] module code: from the compilation cache ({ms:.1} ms)")
            }
            Settled::Kept => {
                format!("[host info] module code: compiled ({ms:.1} ms) and kept for the next load")
            }
            Settled::Compiled => format!("[host info] module code: compiled ({ms:.1} ms)"),
            Settled::Refused => format!(
                "[host warn] module code: the cached code was not usable and is dropped; compiled ({ms:.1} ms)"
            ),
            Settled::Ignored => {
                "[host] module code: report ignored: a cache hit without code offered".into()
            }
        });
    }

    /// The sandbox report of tab `id`'s process (SPEC-9.1.3), or `None` when
    /// its load was answered without one. A report counts only before the
    /// load is answered, while no page code has run in the process, and
    /// only once: one after that could come from the page and is ignored.
    /// No report counts as no sandbox. A sandbox that is not whole goes to
    /// the tab's log in detail and to the chrome as its marker.
    fn sandbox_reported(&mut self, id: TabId, report: Option<crate::sandbox::Report>) {
        let active = Some(id) == self.active_tab();
        let Some(tab) = find_tab(&mut self.tabs, id) else {
            return;
        };
        let Some(conn) = tab.conn.as_ref().filter(|c| c.is_process()) else {
            return;
        };
        if tab.sandbox.is_some() || tab.state != State::Loading {
            if report.is_some() {
                tab.log(
                    "[host] sandbox report ignored: it counts only before the load is answered"
                        .into(),
                );
            }
            return;
        }
        let own = report.unwrap_or_else(|| crate::sandbox::Report {
            layers: Vec::new(),
            warnings: vec!["the tab process sent no sandbox report".into()],
        });
        let sandbox = conn.host_sandbox().clone().and(&own);
        if sandbox.marker().is_some() {
            tab.log(format!("[host warn] sandbox: {sandbox}"));
        }
        tab.sandbox = Some(sandbox);
        if active {
            self.frame_dirty = true;
        }
    }

    /// A live tab's process sent its page's storage: after a suspend
    /// ([`ToShell::Storage`]) or, `snapshot`, in answer to the shell's ask
    /// while the page runs ([`ToShell::StorageSnapshot`], SPEC-9.5.4).
    /// Both are saved the same way. A snapshot is taken once per ask: the
    /// pace of those writes is the shell's ([`storage_save_delay_ms`]),
    /// and a tab process, which runs page code, is not trusted to keep it.
    fn storage_answer(&mut self, id: TabId, entries: Vec<crate::ipc::Entry>, snapshot: bool) {
        let size: u64 = entries
            .iter()
            .map(|(k, v)| (k.len() + v.len()) as u64)
            .sum();
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        // A process without a page has nothing of the origin's.
        if !tab.started {
            return;
        }
        if snapshot {
            if !std::mem::take(&mut tab.snapshot_asked) {
                tab.log("[host] storage snapshot not saved: none was asked for".into());
                return;
            }
            // What sets the wait before the next ask; the quota is the
            // most that is believed of a tab process.
            tab.saved_bytes = size.min(tab.storage_quota_bytes);
        }
        let origin = tab.origin.clone();
        let granted = tab.capabilities().has(cap::STORAGE);
        let quota = tab.storage_quota_bytes;
        let mut seen = std::mem::take(&mut tab.seen);
        let saved = self.save_storage(origin.as_deref(), granted, quota, &mut seen, &entries);
        if let Some(tab) = self.tab_mut(id) {
            tab.seen = seen;
            if let Err(e) = saved {
                tab.log(e);
            }
        }
    }

    /// Save a page's storage for `origin` (SPEC-5.2.9): only a page granted
    /// `storage` has anything to save, and only within its quota
    /// (SPEC-9.3.1); the tab process is not trusted to have kept either.
    /// Nothing is persisted headless or for a local file.
    fn save_storage(
        &self,
        origin: Option<&str>,
        granted: bool,
        quota: u64,
        seen: &mut storage::Seen,
        entries: &[crate::ipc::Entry],
    ) -> Result<(), String> {
        let size: u64 = entries
            .iter()
            .map(|(k, v)| (k.len() + v.len()) as u64)
            .sum();
        if !entries.is_empty() && (!granted || size > quota) {
            return Err(format!(
                "[host] storage of {size} bytes not saved: not granted or over the quota"
            ));
        }
        let Some(origin) = origin.filter(|o| !o.starts_with("file:")) else {
            return Ok(());
        };
        if self.config.headless {
            return Ok(());
        }
        let dir = self.config.data_dir.join("storage");
        storage::save_changes(&dir, origin, seen, entries)
            .map_err(|e| format!("[host] storage not saved: {e}"))
    }

    /// A message from a retired process (see [`Retired`]): its storage
    /// answer is saved, its end forgets it, and anything else is dropped.
    fn retired_message(&mut self, id: TabId, generation: u64, inbound: Inbound) {
        let Some(at) = self
            .retired
            .iter()
            .position(|r| r.tab == id && r.generation == generation)
        else {
            return;
        };
        match inbound {
            Inbound::Message(ToShell::Storage(entries)) => {
                let mut r = self.retired.remove(at).expect("found");
                self.save_retired(&mut r, &entries);
                self.unpark();
            }
            // Asked for before the process was let go of: saved, since a
            // process that never answers its shutdown leaves nothing
            // newer. Not its last word, which comes after this and is
            // what a page of the same origin waits for.
            Inbound::Message(ToShell::StorageSnapshot(entries)) => {
                // One per ask, as from a live tab.
                if !std::mem::take(&mut self.retired[at].snapshot_asked) {
                    return;
                }
                let mut r = self.retired.remove(at).expect("found");
                self.save_retired(&mut r, &entries);
                self.retired.insert(at, r);
            }
            Inbound::Gone { .. } => {
                self.retired.remove(at);
                self.unpark();
            }
            Inbound::Message(_) => {}
        }
    }

    /// Save what a process let go of answered with, unless it is not to be.
    fn save_retired(&mut self, r: &mut Retired, entries: &[crate::ipc::Entry]) {
        if r.discard {
            return;
        }
        let origin = Some(r.origin.as_str());
        let saved = self.save_storage(origin, r.storage_granted, r.quota, &mut r.seen, entries);
        if let (Err(e), Some(tab)) = (saved, self.tab_mut(r.tab)) {
            tab.log(format!("{e} (the previous page)"));
        }
    }

    /// True while a process let go of for `origin` may still answer with
    /// its storage.
    fn awaits_storage(&self, origin: Option<&str>) -> bool {
        origin.is_some_and(|o| self.retired.iter().any(|r| r.origin == o))
    }

    /// Start every parked page whose origin no longer awaits a storage
    /// answer: it came, or its process ended without one (killed at its
    /// deadline at the latest), or it was given up (`MAX_RETIRED`).
    fn unpark(&mut self) {
        let ready: Vec<TabId> = self
            .tabs
            .iter()
            .filter(|t| {
                t.parked
                    .as_ref()
                    .is_some_and(|p| !self.awaits_storage(p.origin.as_deref()))
            })
            .map(|t| t.id)
            .collect();
        for id in ready {
            if let Some(page) = self.tab_mut(id).and_then(|t| t.parked.take()) {
                self.start_page(id, *page);
            }
        }
    }

    /// Where a process of generation `generation` delivers: the inbox,
    /// waking the window.
    fn sink_for(&self, generation: u64) -> impl process::Sink {
        let sink = self.inbox_tx.clone();
        let waker = self.config.waker.clone();
        move |tab_id: TabId, inbound: Inbound| {
            let ok = sink
                .send(Incoming::Tab(tab_id, generation, inbound))
                .is_ok();
            waker.wake();
            ok
        }
    }

    /// Tab processes let go of that have not ended yet (each ends by its
    /// deadline, `process::SHUTDOWN_GRACE` after it was let go of): their
    /// storage answers may still come. For drivers that wait for them.
    pub fn retiring(&self) -> usize {
        self.reaper.pending()
    }

    /// Make the pages' own requests with `requester` (tests: one from
    /// `vy_proto::test_net`, whose names resolve as the test says).
    #[cfg(test)]
    pub(crate) fn set_requester(&mut self, requester: vy_proto::Requester) {
        self.loader.set_requester(requester);
    }

    /// A page's own request (SPEC-5.2.7): with `net` granted, to an origin
    /// the manifest named (SPEC-5.2.8) and within the per-minute budget
    /// (SPEC-9.3.1) it goes to the loader; otherwise the request is
    /// answered with the code and never reaches the network.
    fn fetch_for(&mut self, id: TabId, req: i32, method: i32, url: String, body: Vec<u8>) {
        let now = self.now_ms();
        let Some(tab) = find_tab(&mut self.tabs, id) else {
            return;
        };
        let refuse = |tab: &mut Tab, code: i32| {
            tab.log(format!(
                "[host] fetch {req}: {} for {url} (decided by the main process)",
                vy_abi::err::name(code).unwrap_or("E_UNKNOWN")
            ));
            tab.send(&ToTab::FetchResponse {
                id: req,
                status: code,
                body: Vec::new(),
            });
            tab.tick_due = true;
        };
        if let Err(code) = tab.request_verdict(&url) {
            refuse(tab, code);
            return;
        }
        let Some(method) = vy_abi::method::name(method) else {
            refuse(tab, vy_abi::err::E_ARG);
            return;
        };
        // 64 in flight and 256 MB a minute (SPEC-9.3.1, `netlimit`).
        if let Err(code) = tab.net_window.begin(now, (url.len() + body.len()) as u64) {
            refuse(tab, code);
            return;
        }
        self.loader.send(Job::Request {
            tab: id,
            generation: tab.generation,
            id: req,
            method,
            url,
            body,
            page: tab.net_class,
        });
    }

    // ---- capabilities (SPEC-9.2.1) ---------------------------------------

    /// Answer the capability question of the active tab. A click on
    /// "Tillåt" reaches this only once the question has been up for
    /// `DIALOG_ARM_MS` (see `click_chrome`); the model itself is not
    /// timed.
    pub fn answer_ask(&mut self, allow: bool) {
        let now = self.now_ms();
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        if tab
            .question()
            .is_some_and(|q| matches!(q, chrome::Ask::ClearStorage(_)))
        {
            // The question about the page's storage: "Rensa" or "Avbryt".
            tab.clear_ask = false;
            tab.ask_shown(now);
            let id = tab.id;
            if allow {
                self.clear_storage(id);
            } else if let Some(d) = self.devtools.as_mut() {
                d.note = "Sidans lagring lämnades orörd.".into();
            }
            self.relayout();
            self.frame_dirty = true;
            return;
        }
        if tab.id_ask.is_none() && tab.msg_ask.is_some() {
            let id = tab.id;
            self.msg_ask_answered(id, allow);
            self.relayout();
            self.frame_dirty = true;
            return;
        }
        if let Some(ask) = tab.id_ask.clone() {
            let id = tab.id;
            if ask == IdAsk::Login && allow {
                // "Logga in": the login, in the client's own panel. The
                // question stays: it is answered with a no, or with a
                // login and then the question about the page.
                self.open_login(Some(id));
            } else {
                // The question whether the page may know who the user is.
                tab.id_ask = None;
                tab.ask_shown(now);
                if self.panel.as_ref().is_some_and(|p| p.for_tab == Some(id)) {
                    self.panel = None;
                }
                self.identity_answered(id, allow);
            }
            self.relayout();
            self.frame_dirty = true;
            return;
        }
        let Some(name) = tab.asks.pop_front() else {
            return;
        };
        // The next question, if any, appears now.
        tab.ask_shown(now);
        let id = tab.id;
        // Only what may be granted is ever asked about; held to it here
        // too, since the answer is kept.
        if !tab.grantable.contains(&name) {
            return;
        }
        if let Some(scope) = tab.grant_scope.clone() {
            self.grants.set(&scope, name, allow);
        }
        self.set_capability(id, name, allow);
        self.frame_dirty = true;
    }

    /// Grant or revoke `name` for tab `id` now and for the origin from
    /// now on (SPEC-9.2.1); a click on a badge.
    pub fn toggle_capability(&mut self, id: TabId, name: &'static str) {
        let Some(tab) = self.tab(id) else {
            return;
        };
        let Some(r) = tab.caps.iter().find(|r| r.name == name) else {
            return;
        };
        // In restricted mode a badge says what the page asked for and
        // nothing more: a click grants nothing the page may not be
        // granted (SPEC-7.4.3, SPEC-7.4.7).
        if !tab.grantable.contains(&name) {
            return;
        }
        if name == IDENTITY {
            // Not a capability of the page's load: its own way.
            self.toggle_identity(id);
            return;
        }
        if name == MESSAGING {
            self.toggle_messaging(id);
            return;
        }
        let allow = !r.granted;
        if let Some(scope) = tab.grant_scope.clone() {
            self.grants.set(&scope, name, allow);
        }
        self.set_capability(id, name, allow);
        self.frame_dirty = true;
    }

    fn set_capability(&mut self, id: TabId, name: &'static str, allow: bool) {
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        if let Some(r) = tab.caps.iter_mut().find(|r| r.name == name) {
            r.granted = allow;
            r.ask = false;
        }
        if let Some(cap_id) = cap::id(name) {
            if tab.running() {
                tab.send(&ToTab::Grant {
                    cap: cap_id,
                    granted: allow,
                });
                tab.tick_due = true;
            }
        }
    }

    // ---- window ----------------------------------------------------------

    /// The window changed size or DPI.
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width.max(1.0);
        self.height = height.max(1.0);
        if scale.is_finite() && scale > 0.0 {
            self.scale = scale;
        }
        self.relayout();
        self.show_active();
        self.frame_dirty = true;
    }

    /// Ctrl+Plus / Ctrl+Minus / Ctrl+0: the page's font scale, which is
    /// the `scale` the module sees (SPEC-6.3.1).
    pub fn zoom_step(&mut self, step: i32) {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        let at = ZOOM_STEPS
            .iter()
            .position(|z| (*z - tab.zoom).abs() < 1e-3)
            .unwrap_or(4) as i32;
        let next = if step == 0 {
            4
        } else {
            (at + step).clamp(0, ZOOM_STEPS.len() as i32 - 1)
        };
        tab.zoom = ZOOM_STEPS[next as usize];
        tab.rendered = None;
        self.relayout();
        self.show_active();
        self.frame_dirty = true;
    }

    /// Recompute the chrome layout for the current state.
    fn relayout(&mut self) {
        let (dl, layout) = self.draw_chrome();
        let _ = dl;
        self.layout = layout;
    }

    fn draw_chrome(&mut self) -> (Vec<u8>, Layout) {
        let tabs: Vec<TabInfo> = self
            .tabs
            .iter()
            .map(|t| TabInfo {
                id: t.id,
                title: if t.title.is_empty() {
                    t.display.clone()
                } else {
                    t.title.clone()
                },
                loading: t.state == State::Loading,
            })
            .collect();
        let tab = self.tabs.get(self.active);
        let blocks: Vec<Block>;
        let detail: String;
        let page_view = match tab {
            None => PageView::Empty(None),
            Some(t) => match &t.state {
                State::Empty => PageView::Empty(self.welcome),
                State::Loading => PageView::Loading {
                    here: t.load_sent.is_some(),
                },
                State::Running => {
                    if t.under_min {
                        blocks = markdown::parse(
                            t.manifest
                                .as_ref()
                                .and_then(|m| m.fallback.as_deref())
                                .unwrap_or(""),
                        );
                        PageView::Fallback(&blocks)
                    } else {
                        PageView::Page
                    }
                }
                State::Failed(e) => {
                    detail = e.detail();
                    PageView::Error {
                        title: e.title(),
                        detail: &detail,
                        external: e.external_url(),
                    }
                }
                State::Rejected(reason) => {
                    // A page made for a later minor version than this
                    // client has (SPEC-4.3.3) says so, above its fallback
                    // or as the error's title: the reader should know that
                    // a newer client would show the page itself.
                    let newer = t.manifest.as_ref().map(|m| m.abi).filter(|abi| {
                        abi.major == vy_abi::ABI_MAJOR && abi.minor > vy_abi::ABI_MINOR
                    });
                    if let Some(fb) = t.manifest.as_ref().and_then(|m| m.fallback.as_deref()) {
                        let mut shown = markdown::parse(fb);
                        if let Some(abi) = newer {
                            shown.insert(0, Block::Paragraph(needs_newer_client(abi)));
                        }
                        blocks = shown;
                        PageView::Fallback(&blocks)
                    } else {
                        detail = reason.clone();
                        PageView::Error {
                            title: if newer.is_some() {
                                "Sidan kräver en nyare version"
                            } else {
                                "Modulen avvisades"
                            },
                            detail: &detail,
                            external: None,
                        }
                    }
                }
                State::Stopped(reason) | State::Gone(reason) => PageView::Stopped {
                    reason,
                    explanation: stop_explanation(reason, t.origin.is_some()),
                    can_clear: t.origin.is_some(),
                },
            },
        };
        let badges = tab.map(Tab::badges).unwrap_or_default();
        // The account button: only in a client that holds an identity,
        // and only once the wallet has said who the kept one is.
        let account = self.wallet.as_ref().filter(|w| w.known()).map(|w| {
            w.who().map_or_else(
                || chrome::ACCOUNT_NOBODY.to_string(),
                |who| {
                    let mark = if self.id_trouble.is_empty() { "" } else { " !" };
                    chrome::account_label(&format!("{}{mark}", who.name))
                },
            )
        });
        // In full screen, with the mouse locked and nothing of the
        // shell's open, the rows give way to the page (SPEC-11.3.9).
        let bare = self.bare_now().then(|| {
            let origin = tab.and_then(|t| t.origin.as_deref());
            origin.map_or("en fil", |o| o.strip_prefix("vy://").unwrap_or(o))
        });
        let left_out = tab
            .filter(|t| t.state == State::Running)
            .and_then(|t| t.layer_left_out);
        let view = View {
            width: self.width,
            height: self.height,
            tabs: &tabs,
            active: self.active.min(tabs.len().saturating_sub(1)),
            address: &self.address,
            can_back: tab.is_some_and(|t| t.history.can_back()),
            can_forward: tab.is_some_and(|t| t.history.can_forward()),
            restricted: tab
                .is_some_and(|t| !t.trusted && matches!(t.state, State::Running | State::Loading)),
            restriction: tab.and_then(|t| t.restriction),
            sandbox: tab
                .filter(|t| matches!(t.state, State::Running | State::Loading))
                .and_then(|t| t.sandbox.as_ref())
                .and_then(crate::sandbox::Report::marker),
            inaccessible: tab
                .is_some_and(|t| t.state == State::Running && t.has_tree == Some(false)),
            needs_gpu: left_out == Some(LayerDrawer::LeftOut),
            too_slow: left_out == Some(LayerDrawer::TooSlow),
            locked: self.lock.is_some(),
            sealed_box: tab.is_some_and(brev::typing),
            withheld: self.withheld_shown(),
            close_again: self.close_again_shown(),
            sound: self.sound_shown,
            volume: self.volume(),
            listening: self
                .listening_ms
                .map(|_| self.audio.with(|m| m.listening())),
            loading: tab.is_some_and(|t| t.state == State::Loading),
            badges: &badges,
            // A question in the shell's row stands where the address
            // is: while the user types an address it is out of the way.
            ask: tab
                .and_then(Tab::question)
                .filter(|_| !self.address.focused() && !self.close_again_shown()),
            page: page_view,
            zoom: tab.map_or(1.0, |t| t.zoom),
            find: self.find.is_some(),
            devtools: self.devtools.is_some(),
            account: account.as_deref(),
            panel: self.panel.as_ref().map(|p| p.form.is_some()),
            fullscreen: self.fullscreen,
            bare,
        };
        chrome::draw(&view, &mut self.chrome_text, &self.styles)
    }

    /// Leave the page area transparent in the composited frame, for the
    /// window to draw the page under it ([`Shell::page_layer`]; the GL
    /// path), or draw the page into the frame (`false`, the default and
    /// the CPU path).
    pub fn set_page_layer(&mut self, on: bool) {
        if self.page_layer != on {
            self.page_layer = on;
            self.frame_dirty = true;
            for tab in &mut self.tabs {
                tab.rendered = None;
            }
        }
    }

    /// The shell draws for a window (SPEC-11.3.4): a page's 3D layer drawn
    /// without a GPU is drawn only when it is light, and the chrome says
    /// when it is left out. Headless shells, the conformance suite's
    /// among them, leave this off and draw every layer.
    pub fn set_light_layers(&mut self, on: bool) {
        self.light_layers = on;
    }

    /// Who drew the 3D layer of the last page frame drawn, when it had
    /// one.
    pub fn layer_drawer(&self) -> Option<LayerDrawer> {
        self.layer_drawer
    }

    /// What charging the last page frame's 3D layer took, when the GL
    /// path drew it ([`vy_render::FrameInfo::layer_charge`]).
    pub fn layer_charge(&self) -> Option<std::time::Duration> {
        self.layer_charge
    }

    /// A line in a tab's log, from the window's part of the host.
    pub fn log_host(&mut self, tab: TabId, line: &str) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab) {
            tab.log(format!("[host] {line}"));
        }
    }

    /// The line for who drew the last page frame's 3D layer, once for
    /// each of them: for the window's stderr.
    pub fn take_layer_line(&mut self) -> Option<&'static str> {
        let d = self.layer_drawer?;
        let said = &mut self.layer_said[d as usize];
        if std::mem::replace(said, true) {
            return None;
        }
        Some(d.line())
    }

    /// The window's raster path, one line: logged in every open tab now
    /// and in every tab opened later (devtools, *Logg*).
    pub fn set_raster_path(&mut self, line: String) {
        for tab in &mut self.tabs {
            tab.log(format!("[host] {line}"));
        }
        self.raster_line = Some(line);
    }

    /// In layer mode, after [`Shell::frame`]: the page to draw under the
    /// frame, where, and with what. `None` when no page shows.
    pub fn page_layer(&mut self) -> Option<PageLayer<'_>> {
        let place = self.layer?;
        let tab = self.tabs.iter_mut().find(|t| t.id == place.tab)?;
        Some(PageLayer {
            version: (
                place.tab,
                tab.frames,
                place.width,
                place.height,
                place.scale.to_bits(),
                tab.images.generation(),
            ),
            list: &tab.display_list,
            text: &mut tab.text,
            images: &tab.images,
            raster: &mut tab.raster,
            place,
        })
    }

    /// The page of [`Shell::page_layer`] was drawn with `report` (and by
    /// the path its rasterizer is on now): a frame cut short by the
    /// budget is reported to the tab as when the shell draws it
    /// (SPEC-5.3.3), and a change of path is logged.
    pub fn page_drawn(&mut self, tab: TabId, report: vy_render::RasterReport, before: RasterPath) {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab) else {
            return;
        };
        note_raster_change(tab, before);
        self.layer_drawer = layer_drawer_of(tab);
        self.layer_charge = tab.raster.info().layer_charge;
        if note_layer_left_out(tab) {
            // The chrome was drawn before the page: the next frame shows
            // the marker.
            self.frame_dirty = true;
        }
        if report.truncated {
            tab.send(&ToTab::Raster {
                truncated: report.truncated,
                ops_done: report.ops_done as u32,
                units: report.units,
                budget: report.budget,
            });
        }
    }

    /// The window presented a frame, and what that took: kept for
    /// devtools, whose "Bildtid" pane shows what the last frames took.
    /// The pane is drawn again when its lines change, which is once in
    /// [`crate::pace::REFRESH`] frames, so that looking at the numbers
    /// adds a redraw of the panel a second to them and not one a frame.
    pub fn presented(&mut self, sample: crate::pace::Sample) {
        let shown = self.devtools.as_ref().is_some_and(|d| d.pane == Pane::Pace);
        if self.pace.add(sample) && shown {
            self.frame_dirty = true;
        }
    }

    /// The refresh rate of the screen the window is on, in thousandths
    /// of a hertz, when the window system says: a driver that waits for
    /// the screen shows no more frames a second than that ("Bildtid").
    pub fn set_screen(&mut self, millihertz: Option<u32>) {
        self.screen_mhz = millihertz;
    }

    /// What the window's last frames took, with the window they were
    /// drawn in, the screen, this client and the path that draws: all a
    /// reader of a photograph of the pane needs to say why a page gets
    /// the frames a second it gets. Every line is short enough for the
    /// panel to show whole. Nothing before the window has presented a
    /// frame, as in a headless shell.
    fn pace_lines(&self) -> Vec<String> {
        let mut lines = self.pace.lines().to_vec();
        if lines.is_empty() {
            return lines;
        }
        let (w, h) = physical(self.width, self.height, self.scale);
        let scale = (self.scale * 100.0).round() as u32;
        lines.push(format!(
            "fönstret: {w} × {h} px, skala {},{:02}",
            scale / 100,
            scale % 100
        ));
        if let Some(mhz) = self.screen_mhz {
            let tenths = (mhz + 50) / 100;
            lines.push(format!("skärmen: {},{} Hz", tenths / 10, tenths % 10));
        }
        lines.push(match BUILD_COMMIT {
            Some(commit) if !commit.is_empty() => format!(
                "klient: VyberWeb {} ({})",
                vy_runtime::CLIENT_VERSION,
                commit.get(..12).unwrap_or(commit)
            ),
            _ => format!("klient: VyberWeb {}", vy_runtime::CLIENT_VERSION),
        });
        if let Some(path) = &self.raster_line {
            lines.extend(crate::pace::wrap(path));
        }
        lines
    }

    /// The page of [`Shell::page_layer`] could not be drawn: its display
    /// list is refused, as the reference refuses it. Logged in the tab as
    /// when the shell draws the page itself; the window shows no page.
    pub fn page_not_drawn(&mut self, tab: TabId, why: &str) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tab) {
            tab.log(format!("[host] display list not rendered: {why}"));
        }
    }

    /// True when the composited frame changed since it was last taken.
    pub fn needs_redraw(&self) -> bool {
        self.frame_dirty
    }

    /// The composited frame: chrome, the active page in its area, and the
    /// status pill. Recomposited only when something changed.
    pub fn frame(&mut self) -> &RgbaImage {
        self.watch_row();
        if self.frame_dirty {
            self.compose();
            self.frame_dirty = std::mem::take(&mut self.compose_again);
        }
        &self.frame
    }

    /// A number that is the same for two calls of [`Shell::frame`] only
    /// when the frame they returned is the same, pixel for pixel: the
    /// window need not compare two frames of one number to know that
    /// nothing changed. (Two frames of different numbers may be equal.)
    pub fn frame_serial(&self) -> u64 {
        self.frame_serial
    }

    /// The composited frame with its count ([`Shell::frame_serial`]):
    /// the count of the frame returned, whatever was composited to give
    /// it.
    pub fn frame_counted(&mut self) -> (u64, &RgbaImage) {
        self.frame();
        (self.frame_serial, &self.frame)
    }

    /// In a debug build a frame left alone is composited all the way as
    /// well, to see that it is the frame: what is drawn over the page and
    /// not known to [`Shell::plain_layer`] then fails every test that has
    /// the page under the frame, and not only a test written for it
    /// (granskning 0027:1). The frame, its count and the page's place are
    /// left as they were.
    #[cfg(debug_assertions)]
    fn assert_left_alone(&mut self) {
        let kept = std::mem::replace(&mut self.frame, RgbaImage::new(1, 1));
        let (serial, layer) = (self.frame_serial, self.layer);
        self.frame_plain = None;
        self.compose();
        assert!(
            (kept.width, kept.height) == (self.frame.width, self.frame.height)
                && kept.data == self.frame.data,
            "the frame left alone is not the frame composited"
        );
        assert_eq!(layer, self.layer, "the page's place in a frame left alone");
        self.frame = kept;
        self.frame_serial = serial;
    }

    /// The frame composited from nothing kept, and where the page goes
    /// in it: what [`Shell::frame`] and the page's place must be,
    /// whatever was reused. Everything kept is put back, so asking
    /// changes nothing of what is asked about (tests).
    #[cfg(test)]
    pub(crate) fn composited_afresh(&mut self) -> (RgbaImage, Option<LayerPlace>) {
        let chrome = self.chrome_cache.take();
        let frame = std::mem::replace(&mut self.frame, RgbaImage::new(1, 1));
        let (plain, serial, layer, dirty) = (
            self.frame_plain.take(),
            self.frame_serial,
            self.layer,
            self.frame_dirty,
        );
        self.compose();
        let fresh = (std::mem::replace(&mut self.frame, frame), self.layer);
        self.chrome_cache = chrome;
        self.frame_plain = plain;
        self.frame_serial = serial;
        self.layer = layer;
        self.frame_dirty = dirty;
        fresh
    }

    /// Where the page went in the last layered composition (tests).
    #[cfg(test)]
    pub(crate) fn layer(&self) -> Option<LayerPlace> {
        self.layer
    }

    /// Where the active page goes when the window draws it under the
    /// frame, and nothing else is drawn in or over its area: no
    /// selection, no find bar or matches, no devtools, no question, no
    /// link's address. `None` when the page is drawn into the frame (the
    /// CPU path), when no page shows, and when any of those does.
    fn plain_layer(&self) -> Option<LayerPlace> {
        // The account panel is drawn outside the chrome's list too.
        if !self.page_layer
            || self.panel.is_some()
            || self.find.is_some()
            || self.devtools.is_some()
            || self.layout.devtools.is_some()
            || self.hover.is_some()
        {
            return None;
        }
        let tab = self.tabs.get(self.active)?;
        if tab.state != State::Running
            || tab.under_min
            || tab.display_list.is_empty()
            || !tab.selection.is_empty()
            || tab
                .sealed
                .as_ref()
                .is_some_and(vy_sealed::Instance::selecting)
            || tab.question().is_some()
        {
            return None;
        }
        Some(layer_place(self.layout.page, tab.id, tab.zoom, self.scale))
    }

    fn compose(&mut self) {
        let (chrome_dl, layout) = self.draw_chrome();
        // The page's area changed with the shell's state (the rows that
        // give way in full screen, SPEC-11.3.9): the page is told its
        // size (granskning 0073:1).
        let moved = layout.page != self.layout.page;
        self.layout = layout;
        if moved {
            self.show_active();
        }
        let (pw, ph) = physical(self.width, self.height, self.scale);
        let none = ImageCache::empty(0);
        // A page that moves under chrome that stands still, with nothing
        // drawn over it: the frame is the chrome with the page's area
        // clear, as it already is. Copying the chrome and clearing the
        // area again for every frame of the page was most of what this
        // function cost in a large window (docs/notes/bildtid.md).
        // The chrome's pixels are its list at a size and a scale: the
        // same physical size at another scale is other pixels
        // (granskning 0027:4).
        let key = (pw, ph, self.scale.to_bits());
        let same_chrome = matches!(&self.chrome_cache,
            Some((dl, w, h, s, _)) if *dl == chrome_dl && (*w, *h, *s) == key);
        if same_chrome {
            if let Some(place) = self.plain_layer() {
                if self.frame_plain == Some(place.clip) {
                    self.layer = Some(place);
                    #[cfg(debug_assertions)]
                    self.assert_left_alone();
                    return;
                }
            }
        }
        self.frame_serial += 1;
        self.frame_plain = None;
        // The chrome is rasterized again only when its list changed: a
        // page frame alone reuses the cached pixels.
        let cached = match &self.chrome_cache {
            Some((_, _, _, _, img)) if same_chrome => Some(img.clone()),
            _ => None,
        };
        self.frame = match cached {
            Some(img) => img,
            None => {
                let img = match vy_render::render(
                    &chrome_dl,
                    pw,
                    ph,
                    self.scale,
                    &mut self.chrome_text,
                    &none,
                ) {
                    Ok(r) => r.image,
                    Err(_) => RgbaImage::new(pw, ph),
                };
                self.chrome_cache = Some((chrome_dl, key.0, key.1, key.2, img.clone()));
                img
            }
        };
        let page = self.layout.page;
        let scale = self.scale;
        let mut raster_due = None;
        self.layer = None;
        let layered = self.page_layer;
        let light = self.light_layers;
        let mut left_out_changed = false;
        if let Some(tab) = self.tabs.get_mut(self.active) {
            if tab.state == State::Running && !tab.under_min && !tab.display_list.is_empty() {
                let (lw, lh, s) = page_size(page, tab.zoom, scale);
                let (ppw, pph) = physical(lw as f32, lh as f32, s);
                let fresh =
                    !matches!(&tab.rendered, Some((w, h, rs)) if (*w, *h, *rs) == (ppw, pph, s));
                if layered {
                    // The window draws the page (`page_layer`) and reports
                    // its cost (`page_drawn`).
                } else if fresh {
                    let before = tab.raster.path();
                    tab.raster.set_light_layers_only(light);
                    match tab.raster.render(
                        &tab.display_list,
                        ppw,
                        pph,
                        s,
                        &mut tab.text,
                        &tab.images,
                    ) {
                        Ok(report) => {
                            if report.truncated {
                                raster_due = Some(report);
                            }
                            tab.rendered = Some((ppw, pph, s));
                            left_out_changed = note_layer_left_out(tab);
                            self.layer_drawer = layer_drawer_of(tab);
                            self.layer_charge = None;
                        }
                        Err(e) => tab.log(format!("[host] display list not rendered: {e}")),
                    }
                    note_raster_change(tab, before);
                }
                if layered || tab.rendered.is_some() {
                    let (px, py) = (
                        (page.x * scale).round() as i64,
                        (page.y * scale).round() as i64,
                    );
                    let clip = (
                        px,
                        py,
                        (page.w * scale).round() as i64,
                        (page.h * scale).round() as i64,
                    );
                    if layered {
                        // Transparent where the page shows; the overlays
                        // below blend onto it premultiplied, and the window
                        // puts the frame over the page it draws.
                        clear(&mut self.frame, clip);
                        let place = layer_place(page, tab.id, tab.zoom, scale);
                        debug_assert_eq!(
                            (place.width, place.height, place.scale, place.at, place.clip),
                            (ppw, pph, s, (px, py), clip)
                        );
                        self.layer = Some(place);
                    } else {
                        blit(&mut self.frame, tab.raster.image(), px, py, Some(clip));
                    }
                    // The selection, over the page and under nothing else
                    // the shell draws there (SPEC-10.2.2); the page's own
                    // list is untouched.
                    if !tab.selection.is_empty() {
                        let fresh = matches!(&tab.selection_rects,
                            Some((f, sel, _)) if *f == tab.frames && *sel == tab.selection);
                        if !fresh {
                            let runs = selection::runs(&tab.display_list);
                            let rects =
                                selection::rects(&mut tab.text, &tab.sem, &runs, &tab.selection);
                            tab.selection_rects = Some((tab.frames, tab.selection.clone(), rects));
                        }
                        if let Some((_, _, rects)) = &tab.selection_rects {
                            for r in rects {
                                fill_blend(
                                    &mut self.frame,
                                    page_rect_physical(page, tab.zoom, scale, *r),
                                    chrome::SELECTION_OVERLAY,
                                    clip,
                                );
                            }
                        }
                    }
                    // A selection in a letter, over everything the page
                    // drew (SPEC-K.4.3; granskning 0142, fynd 2).
                    for r in tab
                        .sealed
                        .as_mut()
                        .map(|s| s.highlight())
                        .unwrap_or_default()
                    {
                        fill_blend(
                            &mut self.frame,
                            page_rect_physical(
                                page,
                                tab.zoom,
                                scale,
                                Rect::new(r[0], r[1], r[2], r[3]),
                            ),
                            chrome::SELECTION_OVERLAY,
                            clip,
                        );
                    }
                    // Find matches, the current one stronger.
                    if let Some(f) = self.find.as_mut().filter(|f| !f.matches.is_empty()) {
                        let key = (tab.id, tab.frames, f.query(), f.current);
                        if f.rects.as_ref().is_none_or(|(k, _)| *k != key) {
                            let runs = selection::runs(&tab.display_list);
                            let view_h = page.h / tab.zoom;
                            let mut rects = Vec::new();
                            for (i, m) in f.matches.iter().enumerate() {
                                let Some(node) = tab.sem.get(m.index) else {
                                    continue;
                                };
                                if node.y + node.h < 0.0 || node.y > view_h {
                                    continue;
                                }
                                let run = selection::run_for(node, &runs);
                                for r in
                                    selection::span_rects(&mut tab.text, node, run, m.start, m.end)
                                {
                                    rects.push((r, Some(i) == f.current));
                                }
                            }
                            f.rects = Some((key, rects));
                        }
                        if let Some((_, rects)) = &f.rects {
                            for (r, current) in rects {
                                fill_blend(
                                    &mut self.frame,
                                    page_rect_physical(page, tab.zoom, scale, *r),
                                    if *current {
                                        chrome::FIND_CURRENT
                                    } else {
                                        chrome::FIND_MATCH
                                    },
                                    clip,
                                );
                            }
                        }
                    }
                    // The op selected in devtools, outlined.
                    let selected = self
                        .devtools
                        .as_ref()
                        .filter(|d| d.pane == Pane::DisplayList)
                        .and_then(|d| d.selected_op);
                    if let Some(r) = selected
                        .and_then(|i| devtools::op_rect(&tab.display_list, i, &mut tab.text))
                    {
                        let (x, y, w, h) = page_rect_physical(page, tab.zoom, scale, r);
                        let t = (2.0 * scale).round().max(1.0) as i64;
                        fill_blend(&mut self.frame, (x, y, w, h), chrome::OUTLINE_FILL, clip);
                        for edge in [
                            (x, y, w, t),
                            (x, y + h - t, w, t),
                            (x, y, t, h),
                            (x + w - t, y, t, h),
                        ] {
                            fill_blend(&mut self.frame, edge, chrome::OUTLINE, clip);
                        }
                    }
                }
            }
            if let Some(report) = raster_due {
                tab.send(&ToTab::Raster {
                    truncated: report.truncated,
                    ops_done: report.ops_done as u32,
                    units: report.units,
                    budget: report.budget,
                });
            }
        }
        if left_out_changed {
            self.compose_again = true;
        }
        // The question over the shell's own row, after the page: the
        // page is where it would be without the question.
        let ask = self.tabs.get(self.active).and_then(Tab::question);
        if let Some((ask, r)) = ask.zip(self.layout.dialog) {
            let (dl, w, h) = chrome::draw_dialog(&mut self.chrome_text, &self.styles, &ask, r.w);
            let (dw, dh) = physical(w, h, scale);
            if let Ok(res) = vy_render::render(&dl, dw, dh, scale, &mut self.chrome_text, &none) {
                let x = (r.x * scale).round() as i64;
                let y = (r.y * scale).round() as i64;
                blend(&mut self.frame, &res.image, x, y);
            }
        }
        if let (Some(f), Some(r)) = (&self.find, self.layout.find) {
            let label = find::label(&f.query(), f.current, f.matches.len());
            let (dl, w, h) =
                chrome::draw_find(&mut self.chrome_text, &self.styles, &f.field, &label, r.w);
            let (dw, dh) = physical(w, h, scale);
            if let Ok(res) = vy_render::render(&dl, dw, dh, scale, &mut self.chrome_text, &none) {
                let x = (r.x * scale).round() as i64;
                let y = (r.y * scale).round() as i64;
                blend(&mut self.frame, &res.image, x, y);
            }
        }
        if let (Some(panel), Some(r)) = (&self.panel, self.layout.panel) {
            let who = self.wallet.as_ref().and_then(|w| w.who());
            let account = who.map(crate::identity::Who::account_text);
            let asked_by = panel
                .for_tab
                .and_then(|id| self.tabs.iter().find(|t| t.id == id))
                .and_then(|t| t.origin.as_deref())
                .map(|o| o.strip_prefix("vy://").unwrap_or(o));
            let busy = self.wallet.as_ref().is_some_and(|w| w.entering());
            let view = match (&panel.form, who, &account) {
                (Some(form), _, _) => Some(chrome::PanelView::Form {
                    service: &form.service,
                    name: &form.name,
                    password_chars: form.password.chars(),
                    password_focused: form.focus == Some(crate::account::Field::Password),
                    asked_by,
                    // What the form has to say, else what is wrong
                    // with the identity (a logout that left its file).
                    note: if panel.note.is_empty() {
                        &self.id_trouble
                    } else {
                        &panel.note
                    },
                    busy,
                }),
                (None, Some(who), Some(account)) => Some(chrome::PanelView::Who {
                    name: &who.name,
                    service: &who.service,
                    account,
                    note: &self.id_trouble,
                }),
                _ => None,
            };
            if let Some(view) = view {
                let (dl, w, h) =
                    chrome::draw_panel(&mut self.chrome_text, &self.styles, &view, r.w);
                let (dw, dh) = physical(w, h, scale);
                if let Ok(res) = vy_render::render(&dl, dw, dh, scale, &mut self.chrome_text, &none)
                {
                    let x = (r.x * scale).round() as i64;
                    let y = (r.y * scale).round() as i64;
                    blend(&mut self.frame, &res.image, x, y);
                }
            }
        }
        if let Some(r) = self.layout.devtools {
            let lines = self.devtools_lines();
            if let Some(d) = self.devtools.as_mut() {
                let (dl, hits) = chrome::draw_devtools(
                    &mut self.chrome_text,
                    &self.styles,
                    d.pane,
                    &lines,
                    d.scroll,
                    (r.w, r.h),
                );
                d.hits = hits
                    .into_iter()
                    .map(|(h, hit)| (Rect::new(r.x + h.x, r.y + h.y, h.w, h.h), hit))
                    .collect();
                let (dw, dh) = physical(r.w, r.h, scale);
                let fresh =
                    matches!(&d.cache, Some((c, w, h, _)) if *c == dl && (*w, *h) == (dw, dh));
                if !fresh {
                    if let Ok(res) =
                        vy_render::render(&dl, dw, dh, scale, &mut self.chrome_text, &none)
                    {
                        d.cache = Some((dl, dw, dh, res.image));
                    }
                }
                if let Some((_, _, _, img)) = &d.cache {
                    let x = (r.x * scale).round() as i64;
                    let y = (r.y * scale).round() as i64;
                    blit(&mut self.frame, img, x, y, None);
                }
            }
        }
        // A link's address is not shown over a page that holds the mouse:
        // with the rows given way it would stand over the whole window
        // (granskning 0073:7).
        if let Some(url) = self.hover.clone().filter(|_| self.lock.is_none()) {
            let (dl, w, h) = chrome::draw_status(&mut self.chrome_text, &self.styles, &url, page.w);
            let (sw, sh) = physical(w, h, scale);
            if let Ok(r) = vy_render::render(&dl, sw, sh, scale, &mut self.chrome_text, &none) {
                let x = (page.x * scale).round() as i64;
                let y = ((page.bottom() - h) * scale).round() as i64;
                blend(&mut self.frame, &r.image, x, y);
            }
        }
        // In full screen with the rows given way: the line at the top,
        // over the page and over everything (SPEC-11.3.9).
        if let Some((r, line)) = &self.layout.bare {
            let (dl, w, h) = chrome::draw_bare(&mut self.chrome_text, &self.styles, line);
            let (bw, bh) = physical(w, h, scale);
            if let Ok(res) = vy_render::render(&dl, bw, bh, scale, &mut self.chrome_text, &none) {
                let x = (r.x * scale).round() as i64;
                let y = (r.y * scale).round() as i64;
                blend(&mut self.frame, &res.image, x, y);
            }
        }
        // Nothing was drawn in or over the page's area: the next frame
        // of the page finds the frame as it should be.
        self.frame_plain = self.plain_layer().map(|place| place.clip);
    }

    // ---- ticks -----------------------------------------------------------

    /// Send a tick to the active tab when one is due and none is pending
    /// (SPEC-6.2.1); the headless clock advances by a frame.
    pub fn tick(&mut self) {
        // The rows gave way or came back since the last tick: the page is
        // told its size before it draws (granskning 0073:1).
        let bare = self.bare_now();
        if bare != self.was_bare {
            self.was_bare = bare;
            let before = self.layout.page;
            self.relayout();
            if self.layout.page != before {
                self.show_active();
            }
        }
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        tab.tell_end();
        if !tab.running() || tab.hidden || tab.tick_pending || !(tab.tick_due || tab.wants_more) {
            return;
        }
        if self.config.headless {
            self.clock_headless += FRAME_MS;
        }
        let now = if self.config.headless {
            self.clock_headless
        } else {
            self.started.elapsed().as_millis() as i64
        };
        let tab = &mut self.tabs[self.active];
        tab.tick_due = false;
        tab.tick_pending = true;
        // The locked mouse's movement since the last frame, as one
        // `POINTER_DELTA` before it (SPEC-E.2.3); what does not make a
        // whole hundredth waits for the next.
        if self.lock == Some(tab.id) {
            let (dx, dy) = (x100(self.lock_delta.0), x100(self.lock_delta.1));
            if dx != 0 || dy != 0 {
                self.lock_delta.0 -= dx as f32 / 100.0;
                self.lock_delta.1 -= dy as f32 / 100.0;
                tab.send(&ToTab::Event {
                    kind: event::POINTER_DELTA,
                    a: dx,
                    b: dy,
                    c: self.buttons,
                    d: self.modifiers,
                    clock_ms: now,
                });
            }
        }
        // And the gamepad's state, when the page has another
        // (SPEC-L.33.2).
        if self.pad.tab == Some(tab.id) {
            if let Some([a, b, c, d]) = self.pad.next() {
                tab.send(&ToTab::Event {
                    kind: event::PAD,
                    a,
                    b,
                    c,
                    d,
                    clock_ms: now,
                });
                // A button let go of before the frame is up in the next.
                tab.tick_due = self.pad.waits();
            }
        }
        tab.send(&ToTab::Tick { clock_ms: now });
    }

    // ---- the gamepad (SPEC appendix L.33) ---------------------------------

    /// The turn of the page that may have a gamepad now, for
    /// [`crate::pad::Pads::want`]: the one shown, in a window with focus,
    /// asked nothing by the shell, whose manifest says ABI 1.9 or later.
    /// Checked whenever the window settles, as the mouse lock is: a page
    /// that may no longer have it is told that it is at rest
    /// (SPEC-L.33.4), and the next one begins without a press
    /// (SPEC-L.33.3).
    pub fn pad_turn(&mut self) -> Option<u64> {
        let who = self.tabs.get(self.active).and_then(|t| {
            let new_enough = t.manifest.as_ref().is_none_or(|m| m.abi.minor >= 9);
            (new_enough && t.replay.is_none() && self.lock_may_hold(t.id)).then_some(t.id)
        });
        if who != self.pad.tab {
            self.leave_pad(true);
            self.pad.tab = who;
            self.pad.turn += 1;
        }
        who.map(|_| self.pad.turn)
    }

    /// The page that has the gamepad has it no longer. `told`: it is still
    /// there and gets the pad at rest.
    fn leave_pad(&mut self, told: bool) {
        let Some(id) = self.pad.tab.take() else {
            return;
        };
        let at_rest = self.pad.leave();
        let now = self.now_ms();
        if let Some(tab) = self.tab_mut(id).filter(|t| told && !at_rest && t.running()) {
            tab.send(&ToTab::Event {
                kind: event::PAD,
                a: 0,
                b: 0,
                c: 0,
                d: 0,
                clock_ms: now,
            });
            tab.tick_due = true;
        }
    }

    /// What the gamepad said since the last time, for the page whose turn
    /// it was read in; late for a page that no longer has it.
    pub fn pad_read(&mut self, read: crate::pad::Read) {
        let Some(id) = self.pad.tab.filter(|_| read.turn == self.pad.turn) else {
            return;
        };
        self.pad.now = read.state;
        self.pad.pressed |= read.pressed;
        if let Some(tab) = self.tab_mut(id) {
            tab.tick_due = true;
            if read.pressed != 0 {
                // The press without which its page is not heard, and no
                // press for anything else (SPEC-L.33.5, SPEC-F.2.9).
                tab.sound_pressed = true;
            }
        }
    }

    // ---- identity (SPEC appendix G) ---------------------------------------

    /// Start the thread that holds the user's identity, kept in `keep`,
    /// reaching ID services through `connect` and reading the time from
    /// `clock`. What it says comes through the inbox.
    pub fn start_wallet(
        &mut self,
        keep: vy_id::keep::Keep,
        connect: crate::identity::Connect,
        clock: crate::identity::Clock,
    ) {
        let sink = self.inbox_tx.clone();
        let waker = self.config.waker.clone();
        self.wallet = Some(crate::identity::Wallet::start(
            keep,
            connect,
            clock,
            move |done| {
                let _ = sink.send(Incoming::Wallet(done));
                waker.wake();
            },
        ));
    }

    /// Who is logged in to the client, as far as the wallet has said.
    pub fn who(&self) -> Option<&crate::identity::Who> {
        self.wallet.as_ref().and_then(|w| w.who())
    }

    /// The wallet has said who the kept identity is: before that nobody
    /// is known to be logged in and nobody is known not to be.
    pub fn wallet_known(&self) -> bool {
        self.wallet.as_ref().is_some_and(|w| w.known())
    }

    /// What a page whose answers are kept under `scope`, and which may
    /// be granted `grantable`, may ask of identity (SPEC-G.2.2): nothing
    /// when it does not ask for `identity` or may not be granted it, or
    /// the user has said no; without a question when the account that
    /// is logged in has said yes (SPEC-G.2.6); else after a question.
    fn id_state_of(&self, scope: Option<&str>, grantable: &[&'static str]) -> u8 {
        let Some(scope) = scope.filter(|_| grantable.contains(&IDENTITY)) else {
            return crate::ipc::ID_OFF;
        };
        let account = self.who().map(|w| w.account);
        match self.grants.identity(scope, account.as_ref()) {
            Some(false) => crate::ipc::ID_OFF,
            Some(true) => crate::ipc::ID_ON,
            None => crate::ipc::ID_ASK,
        }
    }

    /// Decide anew what tab `id`'s page may ask of identity and, when
    /// that changed, say so to its runtime and to the badge. `tell`: the
    /// page hears of it as `CAPABILITY` 7 (SPEC-G.2.6), which a no to
    /// the question is not.
    fn refresh_identity(&mut self, id: TabId, tell: bool) {
        let Some(tab) = self.tab(id) else {
            return;
        };
        let state = self.id_state_of(tab.grant_scope.as_deref(), &tab.grantable);
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        if tab.id_state == state {
            return;
        }
        // What the page hears of is `identity` given or taken back: a
        // change between "ask first" and "no" is neither.
        let was_on = tab.id_state == crate::ipc::ID_ON;
        let is_on = state == crate::ipc::ID_ON;
        tab.id_state = state;
        if let Some(r) = tab.caps.iter_mut().find(|r| r.name == IDENTITY) {
            r.granted = is_on;
            r.ask = false;
        }
        if tab.running() {
            tab.send(&ToTab::Identity {
                grant: state,
                tell: tell && was_on != is_on,
            });
            tab.tick_due = true;
        }
        self.frame_dirty = true;
    }

    /// A page asked for an assertion over `challenge`, and its runtime
    /// gave the request the id `request` (SPEC-G.2.2). The tab process
    /// runs page code, so nothing it says is taken for granted
    /// (SPEC-G.2.5): whether the page may ask at all is decided here,
    /// from the manifest the shell fetched and the user's answer; a
    /// question to the user is put only when the shell itself gave this
    /// tab a press the user made, within the window, that has not led to
    /// a question already, to the tab that is shown, in a window that
    /// has the focus, while nothing else waits for the user's answer;
    /// and the origin the assertion is for is the one the shell fetched
    /// the page from.
    fn id_requested(&mut self, id: TabId, request: i32, challenge: Vec<u8>) {
        let now = self.now_ms();
        let shown = self.index_of(id) == Some(self.active) && self.focused;
        let has_user = self.wallet.is_some();
        let Some(tab) = self.tab(id) else {
            return;
        };
        // One request waits at a time (SPEC-G.2.2): a second from a tab
        // whose runtime let it through is not the page's to make.
        let state = self.id_state_of(tab.grant_scope.as_deref(), &tab.grantable);
        let sane = (1..=vy_abi::id::MAX_CHALLENGE as usize).contains(&challenge.len())
            && tab.origin.is_some()
            && tab.id_pending.is_none();
        let pressed = tab
            .id_press_ms
            .is_some_and(|at| now - at <= GESTURE_WINDOW_MS);
        let may_ask = pressed
            && shown
            && tab.running()
            && !tab.hidden
            && tab.question().is_none()
            && !self.form_open();
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        // 30 in a minute, counted here too: a tab process that has been
        // taken over is held to what its runtime would hold a page to.
        while tab.id_times.front().is_some_and(|at| now - at >= 60_000) {
            tab.id_times.pop_front();
        }
        let sane = sane && tab.id_times.len() < vy_abi::id::MAX_REQUESTS_PER_MINUTE as usize;
        if sane {
            tab.id_times.push_back(now);
        }
        if !sane || state == crate::ipc::ID_OFF {
            tab.log(format!(
                "[host] id_sign {request}: E_DENIED (decided by the main process)"
            ));
            tab.send(&ToTab::IdSigned {
                id: request,
                code: vy_abi::err::E_DENIED,
                assertion: Vec::new(),
            });
            tab.tick_due = true;
            return;
        }
        tab.id_pending = Some(IdPending {
            request,
            challenge,
            ticket: None,
        });
        if state == crate::ipc::ID_ON {
            self.id_sign_for(id);
            return;
        }
        if !has_user {
            // A client without a user: the answer is no, and it is kept
            // as anybody's no is (SPEC-G.2.8).
            self.identity_answered(id, false);
            return;
        }
        // The user has to be asked something: who they are, or whether
        // the page may know it.
        if !may_ask {
            if let Some(tab) = self.tab_mut(id) {
                tab.log(format!(
                    "[host] id_sign {request}: E_DENIED (the client may not ask now: no unused press of the user's given to the page within {GESTURE_WINDOW_MS} ms, its tab is not the one shown in a window with the focus, or another question or a login waits)"
                ));
            }
            self.id_answer(id, Err(vy_abi::err::E_DENIED));
            return;
        }
        // The press has led to a question, and is used.
        if let Some(tab) = self.tab_mut(id) {
            tab.id_press_ms = None;
        }
        self.ask_identity(id);
    }

    /// Put the question whether tab `id`'s page may know who the user
    /// is (SPEC-G.2.1), or, when nobody is logged in, whether to log in
    /// for it or say no. The mouse is the user's for it (SPEC-E.2.4),
    /// and the question cannot be answered until it has been up a
    /// moment (`DIALOG_ARM_MS`): not by the press that raised it.
    fn ask_identity(&mut self, id: TabId) {
        let now = self.now_ms();
        let ask = match self.who() {
            Some(who) => IdAsk::Who(who.clone()),
            None => IdAsk::Login,
        };
        if self.lock == Some(id) {
            self.release_lock(vy_abi::lock::BY_CLIENT);
        }
        if let Some(tab) = self.tab_mut(id) {
            tab.id_ask = Some(ask);
            tab.ask_shown(now);
        }
        self.relayout();
        self.frame_dirty = true;
    }

    /// The user answered whether tab `id`'s page may know who they are.
    /// The answer is kept for the page's origin (SPEC-G.2.1), or for its
    /// origin and key when its publisher is not confirmed (SPEC-G.2.7):
    /// a yes for the account that is logged in (SPEC-G.2.6), a no for
    /// whoever is, also nobody.
    fn identity_answered(&mut self, id: TabId, allow: bool) {
        let account = self.who().map(|w| w.account);
        let Some(tab) = self.tab(id) else {
            return;
        };
        // Held to what may be granted here too, since the answer is kept.
        let scope = tab
            .grant_scope
            .clone()
            .filter(|_| tab.grantable.contains(&IDENTITY));
        let yes_for = account.filter(|_| allow);
        let Some(scope) = scope.filter(|_| allow == yes_for.is_some()) else {
            self.id_answer(id, Err(vy_abi::err::E_DENIED));
            return;
        };
        self.grants.set_identity(&scope, yes_for);
        if allow {
            // Told before the assertion comes (SPEC-G.2.6).
            self.refresh_identity(id, true);
            self.id_sign_for(id);
        } else {
            // A no takes nothing back: no `CAPABILITY`, and from now on
            // `id_sign` is `E_DENIED` (SPEC-G.2.2).
            self.refresh_identity(id, false);
            self.id_answer(id, Err(vy_abi::err::E_DENIED));
        }
        self.settle_identity();
    }

    /// The answer about identity changed for some origin: every open
    /// page of it is told and shows what it has (SPEC-G.2.6), not only
    /// the one in whose tab the answer was given, and a question or a
    /// request of theirs that the answer settles is settled (review
    /// 0069:3).
    fn settle_identity(&mut self) {
        let now = self.now_ms();
        let ids: Vec<TabId> = self.tabs.iter().map(|t| t.id).collect();
        for id in ids {
            self.refresh_identity(id, true);
            let Some(tab) = self.tab_mut(id) else {
                continue;
            };
            let state = tab.id_state;
            if tab.id_ask.is_none() || state == crate::ipc::ID_ASK {
                continue;
            }
            tab.id_ask = None;
            tab.ask_shown(now);
            if state == crate::ipc::ID_ON {
                self.id_sign_for(id);
            } else {
                self.id_answer(id, Err(vy_abi::err::E_DENIED));
            }
        }
        self.relayout();
        self.frame_dirty = true;
    }

    /// Have the wallet make the assertion tab `id`'s page waits for, for
    /// the origin the shell fetched the page from.
    fn id_sign_for(&mut self, id: TabId) {
        if self.tab(id).is_none_or(|t| t.id_pending.is_none()) {
            return;
        }
        self.id_ticket += 1;
        let ticket = self.id_ticket;
        let job = self.tab_mut(id).and_then(|tab| {
            let origin = tab.origin.clone()?;
            let pending = tab.id_pending.as_mut()?;
            pending.ticket = Some(ticket);
            Some((origin, pending.challenge.clone()))
        });
        let sent = match (job, &self.wallet) {
            (Some((origin, challenge)), Some(wallet)) => wallet.assert(ticket, &origin, challenge),
            _ => false,
        };
        if !sent {
            self.id_answer(id, Err(vy_abi::err::E_DENIED));
        }
    }

    /// Answer the request tab `id`'s page waits on, once (SPEC-G.2.3).
    fn id_answer(&mut self, id: TabId, answer: Result<Vec<u8>, i32>) {
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        let Some(pending) = tab.id_pending.take() else {
            return;
        };
        let (code, assertion) = match answer {
            Ok(assertion) => (vy_abi::err::OK, assertion),
            Err(code) => (code, Vec::new()),
        };
        if tab.running() {
            tab.send(&ToTab::IdSigned {
                id: pending.request,
                code,
                assertion,
            });
            tab.tick_due = true;
        }
    }

    /// The wallet said something: who is logged in now, why a login did
    /// not go, or an assertion.
    fn wallet_said(&mut self, done: crate::identity::Done) {
        use crate::identity::Done;
        let Some(wallet) = self.wallet.as_mut() else {
            return;
        };
        wallet.heard(&done);
        match done {
            Done::Asserted { ticket, answer } => {
                let waiting = self
                    .tabs
                    .iter()
                    .find(|t| {
                        t.id_pending
                            .as_ref()
                            .is_some_and(|p| p.ticket == Some(ticket))
                    })
                    .map(|t| t.id);
                // A page that left before its answer came gets none
                // (SPEC-G.2.3).
                if let Some(id) = waiting {
                    self.id_answer(id, answer.map_err(crate::identity::code));
                }
            }
            Done::Refused(why) => {
                if let Some(panel) = self.panel.as_mut() {
                    panel.note = why;
                }
                self.frame_dirty = true;
            }
            Done::Trouble(why) => {
                self.id_trouble = why;
                self.frame_dirty = true;
            }
            Done::Who(Some(who)) => {
                // Logged in. The panel has done its work. Every page the
                // account has said yes to before has `identity`, and a
                // page that waited for a login is asked about now, as
                // any page is: logging in is not saying yes.
                let now = self.now_ms();
                self.panel = None;
                self.id_trouble.clear();
                // The service the user chose, for the next login.
                self.last_service = who.service.clone();
                if !self.config.headless {
                    let _ = std::fs::write(
                        self.config.data_dir.join(ID_SERVICE_FILE),
                        &self.last_service,
                    );
                }
                let ids: Vec<TabId> = self.tabs.iter().map(|t| t.id).collect();
                for id in ids {
                    self.refresh_identity(id, true);
                    let Some(tab) = self.tab_mut(id) else {
                        continue;
                    };
                    if tab.id_ask != Some(IdAsk::Login) {
                        continue;
                    }
                    match tab.id_state {
                        crate::ipc::ID_ASK => {
                            // A new question: it is armed anew.
                            tab.id_ask = Some(IdAsk::Who(who.clone()));
                            tab.ask_shown(now);
                        }
                        state => {
                            tab.id_ask = None;
                            tab.ask_shown(now);
                            if state == crate::ipc::ID_ON {
                                self.id_sign_for(id);
                            } else {
                                self.id_answer(id, Err(vy_abi::err::E_DENIED));
                            }
                        }
                    }
                }
                self.msg_logged_in(&who);
                self.relayout();
                self.frame_dirty = true;
            }
            Done::Brev { ticket, answer } => self.msg_heard(ticket, answer),
            Done::Who(None) => {
                // Nobody is logged in: at the start, or after a logout,
                // which takes `identity` back from every page and
                // forgets every yes (SPEC-G.2.6). A request the wallet
                // was making an assertion for is answered no
                // (SPEC-G.2.3). A question about the account that left
                // becomes the question whether to log in, and its
                // request waits on: a page that has not been told yes
                // sees nothing of a logout (review 0069:6).
                let now = self.now_ms();
                self.id_trouble.clear();
                self.grants.forget_identity_yeses();
                let ids: Vec<TabId> = self.tabs.iter().map(|t| t.id).collect();
                for id in ids {
                    let Some(tab) = self.tab_mut(id) else {
                        continue;
                    };
                    if matches!(tab.id_ask, Some(IdAsk::Who(_))) {
                        tab.id_ask = Some(IdAsk::Login);
                        tab.ask_shown(now);
                    }
                    if tab.id_pending.as_ref().is_some_and(|p| p.ticket.is_some()) {
                        self.id_answer(id, Err(vy_abi::err::E_DENIED));
                    }
                    self.refresh_identity(id, true);
                }
                self.msg_logged_out();
                if self.panel.as_ref().is_some_and(|p| p.form.is_none()) {
                    self.panel = None;
                }
                self.relayout();
                self.frame_dirty = true;
            }
        }
    }

    /// A click on the `identity` badge of tab `id` (SPEC-G.2.6). The
    /// badge says what the page has. Where the page has `identity`, the
    /// click takes it back: the yes is forgotten, the page is told, and
    /// its pages are asked about as the first time. Where it has not,
    /// the click puts the question, also over a no that was kept: the
    /// badge never gives anything itself.
    fn toggle_identity(&mut self, id: TabId) {
        let has_user = self.wallet.is_some();
        let Some(tab) = self.tab(id) else {
            return;
        };
        let scope = tab
            .grant_scope
            .clone()
            .filter(|_| tab.grantable.contains(&IDENTITY));
        let Some(scope) = scope else {
            return;
        };
        if tab.id_state == crate::ipc::ID_ON {
            self.grants.forget_identity(&scope);
            // Taken back before an answer came: a no (SPEC-G.2.3).
            self.id_answer(id, Err(vy_abi::err::E_DENIED));
            self.settle_identity();
        } else if has_user && tab.running() && !tab.hidden && tab.question().is_none() {
            // The user asks to be asked: a no that was kept is forgotten
            // with that, so that a login on the way to the answer is
            // followed by the question (review 0069:14).
            self.grants.forget_identity(&scope);
            self.settle_identity();
            self.ask_identity(id);
        }
        self.relayout();
        self.frame_dirty = true;
    }

    /// The page of tab `id` is gone: what it waited for is nobody's, and
    /// a login it opened is the user's own from here on.
    fn drop_identity(&mut self, id: TabId) {
        let now = self.now_ms();
        if let Some(tab) = self.tab_mut(id) {
            tab.id_pending = None;
            tab.id_ask = None;
            tab.id_press_ms = None;
            // And what it asked of Brev (SPEC-J.2.5).
            tab.msg_pending.clear();
            tab.msg_ask = None;
            tab.msg_press_ms = None;
            tab.ask_shown(now);
        }
        if let Some(panel) = self.panel.as_mut().filter(|p| p.for_tab == Some(id)) {
            panel.for_tab = None;
        }
    }

    // ---- the account panel (SPEC-G.2.5) ------------------------------------

    fn panel_typing(&self) -> bool {
        self.panel
            .as_ref()
            .is_some_and(crate::account::Panel::typing)
    }

    /// The login form is open. While it is, no key, no text and no
    /// press goes to a page, whichever field has the keys or none: the
    /// page draws under the form as ever, and what is typed with the
    /// form in sight is a password (review 0069:1, 0069:2).
    fn form_open(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| p.form.is_some())
    }

    /// Open the login form, for tab `for_tab` when a page's request is
    /// why. The service's host is filled in with the one the user chose
    /// last, else VyberWeb's own ([`DEFAULT_ID_SERVICE`]), and with no
    /// other: never the host of the page shown, which
    /// would make a login to the site in front of the user of a name
    /// and a password typed without a thought (review 0069:4).
    fn open_login(&mut self, for_tab: Option<TabId>) {
        // A form the user already has open stays as it is, with what is
        // typed in it: a page that asks does not empty it or take the
        // keys to it.
        if let Some(panel) = self.panel.as_mut().filter(|p| p.form.is_some()) {
            if panel.for_tab.is_none() {
                panel.for_tab = for_tab;
            }
            self.frame_dirty = true;
            return;
        }
        let service = self.last_service.clone();
        self.address.blur();
        self.close_find();
        if self.lock.is_some() {
            self.release_lock(vy_abi::lock::BY_CLIENT);
        }
        self.panel = Some(crate::account::Panel::login(&service, for_tab));
        self.relayout();
        self.frame_dirty = true;
    }

    /// What the account panel says under its fields: why the last login
    /// did not go. `None` when no panel is open.
    pub fn panel_note(&self) -> Option<&str> {
        self.panel.as_ref().map(|p| p.note.as_str())
    }

    /// The account button: open the panel, with the form or with who is
    /// logged in, or close it.
    pub fn toggle_panel(&mut self) {
        if self.panel.is_some() {
            self.close_panel();
        } else if self.who().is_some() {
            self.address.blur();
            self.close_find();
            self.release_lock(vy_abi::lock::BY_CLIENT);
            self.panel = Some(crate::account::Panel::account());
            self.relayout();
            self.frame_dirty = true;
        } else if self.wallet.is_some() {
            self.open_login(None);
        }
    }

    /// Close the panel. A page's question that it was opened for
    /// stays where it is: closing the login is not an answer to it.
    pub fn close_panel(&mut self) {
        if self.panel.take().is_none() {
            return;
        }
        self.relayout();
        self.frame_dirty = true;
    }

    fn panel_key(&mut self, code: i32, ctrl: bool, shift: bool) {
        let action = match self.panel.as_mut() {
            Some(panel) => panel.key(code, ctrl, shift, self.config.clipboard.as_mut()),
            None => return,
        };
        self.panel_act(action);
        self.frame_dirty = true;
    }

    fn click_panel(&mut self, x: f32, y: f32) {
        use crate::account::{Action, Field};
        let parts = self.layout.panel_parts;
        let form = self.panel.as_ref().is_some_and(|p| p.form.is_some());
        let action = if parts.close.contains(x, y) {
            Action::Close
        } else if form && parts.login.contains(x, y) {
            Action::Login
        } else if form && parts.register.contains(x, y) {
            Action::Register
        } else if !form && parts.logout.contains(x, y) {
            Action::Logout
        } else {
            let field = Field::ALL
                .into_iter()
                .zip(parts.fields)
                .find(|(_, r)| form && r.contains(x, y))
                .map(|(f, _)| f);
            // A click beside the fields leaves the keys where they are.
            if field.is_some() && form {
                self.address.blur();
                self.blur_find();
                if let Some(f) = self.panel.as_mut().and_then(|p| p.form.as_mut()) {
                    f.focus(field);
                }
            }
            Action::None
        };
        if matches!(action, Action::Close | Action::Logout) {
            self.panel_shut = Some((self.now_ms(), (x, y)));
        }
        self.panel_act(action);
        self.frame_dirty = true;
    }

    fn panel_act(&mut self, action: crate::account::Action) {
        use crate::account::Action;
        match action {
            Action::None => {}
            Action::Close => self.close_panel(),
            Action::Logout => {
                if let Some(wallet) = self.wallet.as_mut() {
                    wallet.leave();
                }
                self.panel = None;
                self.relayout();
            }
            Action::Login | Action::Register => {
                let busy = self.wallet.as_ref().is_none_or(|w| w.entering());
                let Some(form) = self.panel.as_mut().and_then(|p| p.form.as_mut()) else {
                    return;
                };
                if busy {
                    return;
                }
                let (service, name) = form.who();
                let note = if service.is_empty() {
                    "Skriv din ID-tjänsts adress."
                } else if name.is_empty() {
                    "Skriv ditt namn."
                } else if form.password.is_empty() {
                    "Skriv ditt lösenord."
                } else {
                    ""
                };
                if note.is_empty() {
                    let password = form.password.take();
                    self.last_service = service.clone();
                    if let Some(wallet) = self.wallet.as_mut() {
                        wallet.enter(action == Action::Register, &service, &name, password);
                    }
                }
                if let Some(panel) = self.panel.as_mut() {
                    panel.note = note.to_string();
                }
            }
        }
    }

    // ---- the mouse lock (SPEC appendix E) ---------------------------------

    /// The page asked for the lock or let go of it. A lock is given only
    /// after the shell's own checks (SPEC-E.2.7): the tab is the one shown,
    /// runs, the window has focus, nothing waits for the user's answer,
    /// and the shell itself gave the tab a gesture within the window and
    /// since the last release by the user or the shell. The answer is
    /// `POINTER_LOCK`; a release by the page the tab's runtime has
    /// answered already (SPEC-E.2.2).
    fn lock_requested(&mut self, id: TabId, on: bool) {
        if !on {
            if self.lock == Some(id) {
                self.lock = None;
                self.ctrl_from_lock = self.ctrl_held();
                self.lock_told = false;
                self.frame_dirty = true;
            }
            return;
        }
        if self.lock == Some(id) {
            return;
        }
        let now = self.now_ms();
        let may = self.lock_may_hold(id)
            && self.tab(id).is_some_and(|t| {
                t.gesture_since_release
                    && t.lock_gesture_ms
                        .is_some_and(|at| now - at <= GESTURE_WINDOW_MS)
            });
        if may {
            // Given: the page is told once the window holds the pointer
            // ([`Shell::lock_held`]), or that it could not.
            // Another page's lock is the client's to take back.
            self.release_lock(vy_abi::lock::BY_CLIENT);
            self.lock = Some(id);
            if let Some(tab) = self.tab_mut(id) {
                tab.held_lock = true;
            }
            // Ctrl+W is the page's again: a first press before is
            // forgotten, and its words go (granskning 0056, fynd 3).
            self.close_armed = None;
            self.lock_told = false;
            self.lock_delta = (0.0, 0.0);
            self.frame_dirty = true;
            return;
        }
        if let Some(tab) = self.tab_mut(id) {
            tab.send(&ToTab::Event {
                kind: event::POINTER_LOCK,
                a: 0,
                b: vy_abi::lock::UNAVAILABLE,
                c: 0,
                d: 0,
                clock_ms: now,
            });
            tab.tick_due = true;
        }
    }

    /// The window holds the pointer: the page is told, once (SPEC-E.2.2).
    pub fn lock_held(&mut self) {
        let Some(id) = self.lock else {
            return;
        };
        if self.lock_told {
            return;
        }
        self.lock_told = true;
        let now = self.now_ms();
        if let Some(tab) = self.tab_mut(id) {
            tab.send(&ToTab::Event {
                kind: event::POINTER_LOCK,
                a: 1,
                b: 0,
                c: 0,
                d: 0,
                clock_ms: now,
            });
            tab.tick_due = true;
        }
    }

    /// Whether the tab may hold the lock now: it is the one shown, runs,
    /// is not hidden, the window has focus and the shell asks the user
    /// nothing about it (SPEC-E.2.4).
    fn lock_may_hold(&self, id: TabId) -> bool {
        let Some(i) = self.index_of(id) else {
            return false;
        };
        let tab = &self.tabs[i];
        i == self.active
            && tab.running()
            && !tab.hidden
            && !tab.under_min
            && self.focused
            && tab.question().is_none()
            && self.panel.is_none()
    }

    /// Let go of the lock and tell the page why: the user's Escape or the
    /// shell taking the mouse back (SPEC-E.2.4). A new lock needs a new
    /// gesture.
    fn release_lock(&mut self, why: i32) {
        let Some(id) = self.lock.take() else {
            return;
        };
        self.ctrl_from_lock = self.ctrl_held();
        self.lock_delta = (0.0, 0.0);
        self.lock_told = false;
        self.frame_dirty = true;
        let now = self.now_ms();
        if let Some(tab) = self.tab_mut(id) {
            if why == vy_abi::lock::BY_USER || why == vy_abi::lock::BY_CLIENT {
                tab.gesture_since_release = false;
            }
            if tab.running() {
                tab.send(&ToTab::Event {
                    kind: event::POINTER_LOCK,
                    a: 0,
                    b: why,
                    c: 0,
                    d: 0,
                    clock_ms: now,
                });
                tab.tick_due = true;
            }
        }
    }

    // ---- sound (SPEC appendix F) -----------------------------------------

    /// The tab that is heard: the one shown, in a window that has the
    /// focus (SPEC-F.2.6).
    fn heard_tab(&self) -> Option<TabId> {
        let tab = self.tabs.get(self.active)?;
        (self.focused && tab.running() && !tab.hidden).then_some(tab.id)
    }

    /// Tell the mixer which tab is heard now. What any other tab plays
    /// falls silent and does not go on (SPEC-F.2.6). Called wherever
    /// that can have changed, and before anything a tab asks is taken.
    fn hear(&mut self) {
        let heard = self.heard_tab().map(u64::from);
        if self.audio.with(|m| m.set_audible(heard)) {
            // What sounded was cut off, not ended: its marker goes at
            // once and is not held.
            self.sound_last = None;
        }
    }

    /// Tab `id`'s page asked something of sound (SPEC-F.2.9: tried again
    /// here, whatever the tab process says it is).
    fn sound(&mut self, id: TabId, sound: vy_runtime::Sound) {
        self.audio.run_to(self.now_ms());
        self.hear();
        let tab = u64::from(id);
        match sound {
            vy_runtime::Sound::Sample {
                id: sound,
                rate,
                bytes,
            } => {
                if !self.audio.with(|m| m.add(tab, sound, rate, &bytes)) {
                    if let Some(t) = self.tab_mut(id) {
                        t.log("[host] a sound was not taken: not a sound, not a new id, or past the quota (SPEC-F.2.9)".into());
                    }
                }
            }
            vy_runtime::Sound::Open {
                id: sound,
                resource,
            } => {
                if !self.audio.with(|m| m.open_file(tab, sound, resource)) {
                    if let Some(t) = self.tab_mut(id) {
                        t.log("[host] a sound was not taken: no such file in the package, not a new id, or past the quota (SPEC-M.3.9)".into());
                    }
                }
            }
            vy_runtime::Sound::Scene { bytes } => {
                if self.pressed_for_sound(id, "a sound list") && !self.audio.scene(tab, &bytes) {
                    if let Some(t) = self.tab_mut(id) {
                        t.log("[host] a sound list was not taken (SPEC-M.3.9)".into());
                    }
                }
            }
            vy_runtime::Sound::Drop { id: sound } => {
                self.audio.with(|m| m.drop_sound(tab, sound));
            }
            vy_runtime::Sound::Play {
                id: sound,
                left,
                right,
                pitch,
            } => return self.plays(id, &[(sound, [left, right, pitch])]),
        }
        self.mark_sound();
    }

    /// Tab `id`'s page asked for these plays one right after the other:
    /// they begin together (SPEC-11.3.6). Tried again as [`Shell::sound`]
    /// says.
    fn plays(&mut self, id: TabId, plays: &[(u32, [i32; 3])]) {
        self.audio.run_to(self.now_ms());
        self.hear();
        if self.pressed_for_sound(id, "a play") {
            self.audio.play(u64::from(id), plays);
        }
        self.mark_sound();
    }

    /// Whether the user has pressed in tab `id`'s page, without which it
    /// has no `what`; its log is told when not. The press is the shell's
    /// own knowledge: it delivered it, to the page that is loaded now. A
    /// tab process that says its page was pressed in is not taken at its
    /// word.
    fn pressed_for_sound(&mut self, id: TabId, what: &str) -> bool {
        let pressed = self.tab(id).is_some_and(|t| t.sound_pressed);
        if let Some(t) = self.tab_mut(id).filter(|_| !pressed) {
            // A replayed recording gets its presses from the file and not
            // from the shell, so every play of it comes here: its log is
            // told once, and keeps what else it holds (granskning 0051,
            // U4).
            if t.replay.is_none() || !t.sound_refused {
                t.sound_refused = t.replay.is_some();
                t.log(format!(
                    "[host] {what} was not taken: nobody has pressed in the page (SPEC-F.2.9)"
                ));
            }
        }
        pressed
    }

    /// The marker of the shown tab (SPEC-F.2.8): "tystad" for as long as
    /// the user has it silenced, whether or not it plays anything, so
    /// that the way back is always there; otherwise "ljud" while it
    /// sounds and `SOUND_HOLD_MS` after. Drawn anew when it changed, and
    /// looked at again a little later while it can change by itself: a
    /// sound ends without anyone being told.
    fn mark_sound(&mut self) {
        let now = self.now_ms();
        let shown = self.tabs.get(self.active).map(|t| t.id);
        // A list goes on while nobody hears it (SPEC-M.3.7): it is no
        // sound of the shown page then, but is looked at again.
        let heard = self.heard_tab() == shown;
        let (sounds, silenced, goes_on) = shown.map_or((false, false, false), |id| {
            let t = u64::from(id);
            self.audio
                .with(|m| (heard && m.sounding(t), m.muted(t), m.going(t)))
        });
        if let (true, Some(id)) = (sounds, shown) {
            self.sound_last = Some((id, now));
            // Said once, by itself, where it matters and is not known.
            if !self.listening_said
                && self
                    .audio
                    .with(|m| !m.is_chosen() && m.has_places(u64::from(id)))
            {
                self.listening_said = true;
                self.listening_ms = Some(now);
                self.frame_dirty = true;
            }
        }
        let lately = self
            .sound_last
            .is_some_and(|(id, at)| Some(id) == shown && now - at < SOUND_HOLD_MS);
        let mark = if silenced {
            Some(true)
        } else if sounds || lately {
            Some(false)
        } else {
            None
        };
        if mark != self.sound_shown {
            self.sound_shown = mark;
            self.frame_dirty = true;
        }
        self.sound_live = sounds || goes_on || (lately && !silenced);
        self.sound_check = now + SOUND_MARK_MS;
    }

    /// The user silences the shown tab or lets it sound again
    /// (SPEC-F.2.8). Its page is told nothing.
    pub fn toggle_sound(&mut self) {
        let Some(tab) = self.tabs.get(self.active).map(|t| u64::from(t.id)) else {
            return;
        };
        self.audio.with(|m| {
            let silenced = m.muted(tab);
            m.set_muted(tab, !silenced);
        });
        self.mark_sound();
    }

    /// The user hears `by` hundredths more of the shown tab, or less
    /// (SPEC-11.3.6). Its page is told nothing.
    pub fn turn_sound(&mut self, by: i32) {
        if let Some(tab) = self.tabs.get(self.active).map(|t| u64::from(t.id)) {
            self.audio.with(|m| {
                let to = (i32::from(m.volume(tab)) + by).clamp(10, 100);
                m.set_volume(tab, to as u8);
            });
            self.frame_dirty = true;
        }
    }

    /// Whether the address field says how the user listens now.
    pub fn says_listening(&self) -> bool {
        self.listening_ms.is_some()
    }

    /// How much of the shown tab the user hears, in hundredths.
    pub fn volume(&self) -> u8 {
        self.tabs
            .get(self.active)
            .map_or(100, |t| self.audio.with(|m| m.volume(u64::from(t.id))))
    }

    /// The user listens the next way now: in headphones, in mono or to
    /// speakers (SPEC-11.3.15): kept for the next time, and said in the address
    /// field for a moment. No page is told.
    pub fn toggle_listening(&mut self) {
        let listening = self.listening().next();
        self.audio.with(|m| m.choose_listening(Some(listening)));
        if !self.config.headless {
            let _ = std::fs::write(self.config.data_dir.join(LISTENING_FILE), listening.name());
        }
        self.listening_ms = Some(self.now_ms());
        self.frame_dirty = true;
    }

    /// How the user listens: as they said, else as the system says of the
    /// output.
    pub fn listening(&self) -> Listening {
        self.audio.with(|m| m.listening())
    }

    /// Whether the shown tab is silenced by the user.
    pub fn sound_silenced(&self) -> bool {
        self.tabs
            .get(self.active)
            .is_some_and(|t| self.audio.with(|m| m.muted(u64::from(t.id))))
    }

    /// The marker of a page that sounds, as the chrome draws it.
    pub fn sound_marker(&self) -> Option<bool> {
        self.sound_shown
    }

    /// Whether anything tab `id`'s page plays sounds now, heard or
    /// silenced by the user.
    pub fn tab_sounds(&self, id: TabId) -> bool {
        self.audio.with(|m| m.sounding(u64::from(id)))
    }

    /// Tab `id`'s page is gone: what it played falls silent, its sounds
    /// are let go, and its marker is not held (SPEC-F.2.6).
    fn forget_sounds(&mut self, id: TabId) {
        self.audio.with(|m| m.forget(u64::from(id)));
        if self.sound_last.is_some_and(|(tab, _)| tab == id) {
            self.sound_last = None;
        }
    }

    /// The lock ends with its page: navigated away, reloaded, closed or
    /// stopped. No event: the instance is gone (SPEC-E.2.4). So do its
    /// sounds and what plays of them (SPEC-F.2.6).
    fn drop_lock(&mut self, id: TabId) {
        self.forget_sounds(id);
        self.drop_identity(id);
        if self.pad.tab == Some(id) {
            self.leave_pad(false);
        }
        if self.lock == Some(id) {
            self.lock = None;
            self.ctrl_from_lock = self.ctrl_held();
            self.lock_told = false;
            self.lock_delta = (0.0, 0.0);
            self.frame_dirty = true;
        }
        // A press was the page's that had it, not the next one's
        // (SPEC-E.2.7).
        if let Some(tab) = self.tab_mut(id) {
            tab.lock_gesture_ms = None;
            tab.sound_pressed = false;
        }
        self.mark_sound();
    }

    /// True while the window is to hide and hold the pointer. Checked
    /// whenever the window settles: a lock whose tab may no longer hold it
    /// is let go here, with `b = 2` (SPEC-E.2.4).
    pub fn pointer_locked(&mut self) -> bool {
        if let Some(id) = self.lock {
            if !self.lock_may_hold(id) {
                self.release_lock(vy_abi::lock::BY_CLIENT);
            }
        }
        // The same moment settles who is heard (SPEC-F.2.6).
        self.hear();
        self.lock.is_some()
    }

    /// The window could not hold the pointer: the lock is not given after
    /// all (SPEC-E.2.2, `b = 4`).
    pub fn lock_unavailable(&mut self) {
        if self.lock.is_some() {
            let why = if self.lock_told {
                vy_abi::lock::BY_CLIENT
            } else {
                vy_abi::lock::UNSUPPORTED
            };
            self.release_lock(why);
        }
    }

    /// The locked mouse moved by `(dx, dy)`, in the client's own measure
    /// (SPEC-E.2.3, SPEC-11.3.5). Ignored without a lock.
    pub fn pointer_delta(&mut self, dx: f32, dy: f32) {
        let Some(id) = self.lock else {
            return;
        };
        self.lock_delta.0 += dx;
        self.lock_delta.1 += dy;
        if let Some(tab) = self.tab_mut(id) {
            tab.tick_due = true;
        }
    }

    /// The window gained or lost the keyboard focus; losing it lets go of
    /// the lock (SPEC-E.2.4).
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
        if !focused {
            self.release_lock(vy_abi::lock::BY_CLIENT);
        }
        // A window without the focus is not heard (SPEC-F.2.6).
        self.hear();
        self.mark_sound();
    }

    // ---- input -----------------------------------------------------------

    fn page_point(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let page = self.layout.page;
        let tab = self.tabs.get(self.active)?;
        if !page.contains(x, y) || !tab.running() || tab.under_min {
            return None;
        }
        // The find bar lies over the top of the page area: what is
        // under it is the shell's, not the page's.
        if self.layout.find.is_some_and(|f| f.contains(x, y)) {
            return None;
        }
        Some(((x - page.x) / tab.zoom, (y - page.y) / tab.zoom))
    }

    fn send_page_event(&mut self, kind: i32, a: i32, b: i32, c: i32, d: i32) {
        if self.sealed_key(kind, a, b) {
            return;
        }
        let now = self.now_ms();
        let synthetic = self.synthetic;
        // A gesture lets the page read the clipboard for a second
        // (SPEC-5.2.12): a page granted `clipboard` is handed the current
        // one first, when it changed since the last time.
        let fresh_press = kind == event::POINTER_DOWN || (kind == event::KEY_DOWN && c == 0);
        self.answering &= kind != event::KEY_DOWN;
        if fresh_press
            && self
                .tabs
                .get(self.active)
                .is_some_and(|t| t.running() && t.capabilities().has(cap::CLIPBOARD))
        {
            let text = self.config.clipboard.read().unwrap_or_default();
            // Not a letter the client copied (SPEC-K.2.11, beslut 40).
            let bytes = if self.letter_withheld(self.active, &text, "clipboard_read") {
                Vec::new()
            } else {
                text.into_bytes()
            };
            if let Some(tab) = self.tabs.get_mut(self.active) {
                if tab.clipboard_sent.as_ref() != Some(&bytes) {
                    tab.send(&ToTab::Clipboard {
                        bytes: bytes.clone(),
                    });
                    tab.clipboard_sent = Some(bytes);
                }
            }
        }
        if let Some(tab) = self.tabs.get_mut(self.active) {
            if tab.running() {
                tab.send(&ToTab::Event {
                    kind,
                    a,
                    b,
                    c,
                    d,
                    clock_ms: now,
                });
                tab.tick_due = true;
                // A user gesture in this tab, for `open_external_for`:
                // a release or a key press; moves and scrolls are not.
                if kind == event::POINTER_UP || kind == event::KEY_DOWN {
                    tab.gesture_ms = Some(now);
                }
                // And a press for the mouse lock, as the runtime counts
                // them: a button or a key going down, not a repeat, not a
                // release (SPEC-E.2.1, SPEC-E.2.7).
                if kind == event::POINTER_DOWN || (kind == event::KEY_DOWN && c == 0) {
                    tab.lock_gesture_ms = Some(now);
                    tab.gesture_since_release = true;
                    // And for a question about identity, when the user
                    // made it and the page is given it as that event
                    // (SPEC-G.2.2, SPEC-G.2.5): not a key the window
                    // system made up, not a Tab, which is the host's,
                    // and nothing in a recording played back.
                    let users = !synthetic && tab.replay.is_none();
                    if users && !(kind == event::KEY_DOWN && a == key::TAB) {
                        tab.id_press_ms = Some(now);
                        tab.msg_press_ms = Some(now);
                    }
                    // And the press without which its page is not
                    // heard (SPEC-F.2.5, SPEC-F.2.9).
                    tab.sound_pressed = true;
                }
            }
        }
    }

    /// True once the active tab's question has been up for
    /// `DIALOG_ARM_MS`, so that a click on "Tillåt" counts, and the
    /// pointer is not where it stood when the question came: a second
    /// click on what the question now covers is no yes (review 0070:1).
    /// A question that came of an answer to the one before it, where the
    /// pointer then stands, needs no move.
    fn dialog_armed(&self) -> bool {
        let now = self.now_ms();
        let (seen, (x, y)) = self.ask_seen;
        let stood = (self.pointer.0 - x).abs() <= 2.0 && (self.pointer.1 - y).abs() <= 2.0;
        let moved = !stood;
        let since = self.tabs.get(self.active).and_then(|t| t.ask_since);
        moved && since == seen && since.is_some_and(|since| now - since >= DIALOG_ARM_MS)
    }

    fn update_hover(&mut self) {
        let was = self.hover.clone();
        let (x, y) = self.pointer;
        self.hover = self
            .page_point(x, y)
            .and_then(|(px, py)| {
                self.tabs
                    .get(self.active)
                    .and_then(|t| t.link_at(px, py))
                    .map(|l| l.url.clone())
            })
            .or_else(|| {
                // What a shortcut opens, as for a link.
                let welcome = !self.form_open();
                let at = self
                    .layout
                    .shortcuts
                    .iter()
                    .position(|r| welcome && r.contains(x, y))?;
                Some(chrome::SHORTCUTS[at].address.to_string())
            });
        if was != self.hover {
            self.frame_dirty = true;
        }
    }

    /// The pointer moved to `(x, y)` logical window pixels.
    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.watch_row();
        self.answering &= (x, y) == self.pointer;
        self.pointer = (x, y);
        // A locked mouse moves the page, not the pointer (SPEC-E.2.3).
        if self.lock.is_some() {
            return;
        }
        if let Some((px, py)) = self.page_point(x, y) {
            self.in_page = true;
            self.select_drag(px, py);
            self.send_page_event(
                event::POINTER_MOVE,
                x100(px),
                x100(py),
                self.buttons,
                self.modifiers,
            );
        } else if self.in_page {
            self.in_page = false;
            self.send_page_event(event::POINTER_LEAVE, 0, 0, 0, 0);
        }
        self.update_hover();
    }

    /// The pointer left the window.
    pub fn pointer_leave(&mut self) {
        if self.lock.is_some() {
            return;
        }
        self.pointer = (-1.0, -1.0);
        if self.in_page {
            self.in_page = false;
            self.send_page_event(event::POINTER_LEAVE, 0, 0, 0, 0);
        }
        self.update_hover();
    }

    /// Modifier keys changed (`vy_abi::modifier` bits).
    pub fn set_modifiers(&mut self, modifiers: i32) {
        self.modifiers = modifiers;
    }

    /// A pointer button (`vy_abi::button`) went down or up at the last
    /// pointer position.
    pub fn pointer_button(&mut self, button: i32, down: bool) {
        self.watch_row();
        self.answering &= !down;
        let mask = vy_abi::button::mask(button);
        if down {
            self.buttons |= mask;
        } else {
            self.buttons &= !mask;
        }
        // Under a lock a click is the page's alone, at its middle
        // (SPEC-E.2.3): no link, no selection, nothing of the shell's.
        if self.lock.is_some() && self.pointer_locked() {
            let (w, h) = (self.layout.page.w, self.layout.page.h);
            let zoom = self.tabs.get(self.active).map_or(1.0, |t| t.zoom);
            let kind = if down {
                event::POINTER_DOWN
            } else {
                event::POINTER_UP
            };
            self.send_page_event(
                kind,
                x100(w / zoom / 2.0),
                x100(h / zoom / 2.0),
                button,
                self.modifiers,
            );
            return;
        }
        let (x, y) = self.pointer;
        if let Some((px, py)) = self.page_point(x, y) {
            if down && self.address.focused() {
                self.address.blur();
                self.frame_dirty = true;
            }
            if down && self.find_focused() {
                if let Some(f) = self.find.as_mut() {
                    f.field.blur();
                }
                self.frame_dirty = true;
            }
            if self.form_open() {
                // Not the page's: neither the press nor its release.
                return;
            }
            let link = self
                .tabs
                .get(self.active)
                .and_then(|t| t.link_at(px, py))
                .map(|l| l.url.clone());
            let kind = if down {
                event::POINTER_DOWN
            } else {
                event::POINTER_UP
            };
            if button == vy_abi::button::PRIMARY {
                self.select_press(down, px, py);
                self.letter_select(kind, (px, py));
            }
            self.send_page_event(kind, x100(px), x100(py), button, self.modifiers);
            if button == vy_abi::button::PRIMARY {
                if down {
                    if let Some(tab) = self.tabs.get_mut(self.active) {
                        tab.pressed_link = link;
                    }
                } else {
                    let pressed = self
                        .tabs
                        .get_mut(self.active)
                        .and_then(|t| t.pressed_link.take());
                    if let (Some(p), Some(l)) = (pressed, link) {
                        if p == l {
                            self.follow_link(&l);
                        }
                    }
                }
            } else if button == vy_abi::button::BACK && down {
                self.back();
            } else if button == vy_abi::button::FORWARD && down {
                self.forward();
            }
            return;
        }
        if !down || button != vy_abi::button::PRIMARY {
            return;
        }
        self.click_chrome(x, y);
    }

    /// The active tab is empty, and shows the welcome with [`chrome::SHORTCUTS`].
    fn welcome_shown(&self) -> bool {
        self.tabs
            .get(self.active)
            .is_some_and(|t| t.state == State::Empty)
    }

    /// Open shortcut `i` of an empty tab: its address, as if typed.
    pub fn open_shortcut(&mut self, i: usize) {
        if let Some(s) = chrome::SHORTCUTS.get(i) {
            self.address.cancel();
            self.welcome = None;
            self.navigate(s.address);
        }
    }

    /// Tab and Shift+Tab go round the shortcuts of an empty tab, from the
    /// address field too; Enter opens the one that has the keyboard, and
    /// Escape lets it go. False for a key that is not one of these here.
    fn welcome_key(&mut self, code: i32, shift: bool) -> bool {
        if !self.welcome_shown() || self.panel.is_some() || self.find_focused() {
            return false;
        }
        let typing = self.address.focused();
        let n = chrome::SHORTCUTS.len();
        match (code, self.welcome) {
            (key::TAB, at) => {
                self.address.blur();
                self.welcome = Some(match (at.filter(|_| !typing), shift) {
                    (None, false) => 0,
                    (None, true) => n - 1,
                    (Some(i), false) => (i + 1) % n,
                    (Some(i), true) => (i + n - 1) % n,
                });
            }
            (key::ENTER, Some(i)) if !typing => self.open_shortcut(i),
            (key::ESCAPE, Some(_)) if !typing => self.welcome = None,
            _ => return false,
        }
        self.frame_dirty = true;
        true
    }

    /// The shortcuts of an empty tab as the accessibility tree has them
    /// (SPEC-10.2.1): links, ids from 1, in the page's coordinates.
    fn welcome_nodes(&self) -> Vec<vy_runtime::SemNode> {
        let page = self.layout.page;
        let zoom = self.tabs.get(self.active).map_or(1.0, |t| t.zoom);
        chrome::SHORTCUTS
            .iter()
            .zip(&self.layout.shortcuts)
            .enumerate()
            .map(|(i, (s, r))| vy_runtime::SemNode {
                id: i as i32 + 1,
                parent_id: 0,
                role: vy_abi::role::LINK,
                x: (r.x - page.x) / zoom,
                y: (r.y - page.y) / zoom,
                w: r.w / zoom,
                h: r.h / zoom,
                text: format!("{} – {} ({})", s.name, s.line, s.address),
            })
            .collect()
    }

    /// Which shortcut node `id` is, in an empty tab.
    fn welcome_node(&self, id: i32) -> Option<usize> {
        let i = usize::try_from(id).ok()?.checked_sub(1)?;
        (self.welcome_shown() && i < self.layout.shortcuts.len()).then_some(i)
    }

    /// A link the page registered was clicked (SPEC-5.2.10, SPEC-2.1.7).
    /// An `https://` link uses the click's gesture, so the page's own
    /// `navigate` on the same click opens nothing more.
    fn follow_link(&mut self, url: &str) {
        let Some(id) = self.active_tab() else {
            return;
        };
        if is_external(url) {
            self.open_external_for(id, url);
        } else if let Ok(source) = Source::parse(url) {
            self.navigate_tab(id, source, true);
        }
    }

    /// A question in the shell's row is out of sight while an address is
    /// typed and while the account panel lies over the row. Back in
    /// sight it is armed anew (`DIALOG_ARM_MS`): the time
    /// it waited unseen is no time the user had to read it, and a page
    /// can make it wait from its first moment (review 0070:1). Looked
    /// at before every key, press and move of the pointer, and at every
    /// frame.
    fn watch_row(&mut self) {
        let covered = self.address.focused() || self.panel.is_some() || self.close_again_shown();
        let hidden = covered && self.row_question();
        if self.row_hidden && !hidden {
            let now = self.now_ms();
            if let Some(tab) = self.tabs.get_mut(self.active) {
                tab.ask_shown(now);
            }
        }
        self.row_hidden = hidden;
        // Where the pointer stood when the question now shown came.
        let since = self.tabs.get(self.active).and_then(|t| t.ask_since);
        if since != self.ask_seen.0 {
            // Nowhere, when the last press was an answer: the user is
            // answering, and the next question comes where they are.
            let stood = if self.answering {
                (f32::NAN, f32::NAN)
            } else {
                self.pointer
            };
            self.ask_seen = (since, stood);
        }
    }

    /// The active tab has a question, which stands in the shell's own
    /// row and covers it.
    fn row_question(&self) -> bool {
        self.tabs.get(self.active).and_then(Tab::question).is_some()
    }

    /// A click on the question at `(x, y)`: one of its two answers, or
    /// nothing.
    fn click_answer(&mut self, x: f32, y: f32, layout: &Layout) {
        if layout.allow.is_some_and(|r| r.contains(x, y)) {
            // Not before the question has been up for a moment: a page
            // that makes the shell ask right under the user's next click
            // (a reload on pointer movement) gets no grant from it.
            self.watch_row();
            if self.dialog_armed() {
                self.answering = true;
                self.answer_ask(true);
            } else if let Some(tab) = self.tabs.get_mut(self.active) {
                let yes = tab.question().map_or("Tillåt", |q| q.answers().0);
                tab.log(format!(
                    "[host info] click on {yes} ignored: the question has been up for less than {DIALOG_ARM_MS} ms, or the pointer has not moved since it came"
                ));
            }
        } else if layout.deny.is_some_and(|r| r.contains(x, y)) {
            self.answering = true;
            self.answer_ask(false);
        }
    }

    fn click_chrome(&mut self, x: f32, y: f32) {
        let layout = self.layout.clone();
        // A second click where the one that shut the panel landed is
        // not a click on what lay under it (review 0071:8).
        let now = self.now_ms();
        if self.panel_shut.is_some_and(|(at, (px, py))| {
            now - at < DIALOG_ARM_MS && (x - px).abs() <= 2.0 && (y - py).abs() <= 2.0
        }) {
            return;
        }
        // While the shell asks, the mark of a page that sounds stands
        // beside the question or the panel (SPEC-F.2.8): a click there
        // is the mark's, and beside it in the row nothing's.
        let asked = layout.dialog.filter(|_| self.row_question());
        if let Some(over) = layout.panel.or(asked) {
            if layout.sound.is_some_and(|r| r.contains(x, y)) {
                self.toggle_sound();
                return;
            }
            if x >= over.right() && y >= over.y - 2.0 && y < layout.chrome_h {
                return;
            }
        }
        // The account panel lies over the tab strip and the row: a click
        // on it reaches its parts and nothing that lies under it.
        if layout.panel.is_some_and(|r| r.contains(x, y)) {
            self.click_panel(x, y);
            return;
        }
        let hit_tab = layout
            .tabs
            .iter()
            .find(|(_, r, _)| r.contains(x, y))
            .copied();
        if let Some((id, _, close)) = hit_tab {
            if close.contains(x, y) {
                self.close_tab(id);
            } else if let Some(i) = self.index_of(id) {
                self.address.blur();
                self.activate(i);
            }
            self.frame_dirty = true;
            return;
        }
        if layout.new_tab.contains(x, y) {
            self.open_tab(None);
            self.address.focus_all();
            self.frame_dirty = true;
            return;
        }
        if layout.fullscreen.contains(x, y) {
            self.toggle_fullscreen();
            return;
        }
        // A question stands in this row and covers it (SPEC-G.2.5): a
        // click on it reaches its two answers and nothing that lies
        // under it.
        if self.row_question() && layout.dialog.is_some_and(|d| d.contains(x, y)) {
            self.click_answer(x, y, &layout);
            return;
        }
        if layout.back.contains(x, y) {
            self.back();
            return;
        }
        if layout.forward.contains(x, y) {
            self.forward();
            return;
        }
        if layout.reload.contains(x, y) {
            self.reload();
            return;
        }
        if layout.sound.is_some_and(|r| r.contains(x, y)) {
            self.toggle_sound();
            return;
        }
        if layout.account.is_some_and(|r| r.contains(x, y)) {
            self.toggle_panel();
            return;
        }
        if let Some((name, _)) = layout.badges.iter().find(|(_, r)| r.contains(x, y)) {
            if let Some(id) = self.active_tab() {
                self.toggle_capability(id, name);
            }
            return;
        }
        if layout.devtools.is_some_and(|r| r.contains(x, y)) {
            let hit = self.devtools.as_ref().and_then(|d| {
                d.hits
                    .iter()
                    .find(|(r, _)| r.contains(x, y))
                    .map(|(_, h)| *h)
            });
            match hit {
                Some(chrome::DevHit::Pane(p)) => self.set_devtools_pane(p),
                Some(chrome::DevHit::Line(i)) => {
                    if let Some(cmd) = self.devtools_lines().get(i).and_then(|l| l.command.clone())
                    {
                        self.devtools_run(cmd);
                    }
                }
                None => {}
            }
            return;
        }
        if layout.find.is_some_and(|r| r.contains(x, y)) {
            if layout.find_close.is_some_and(|r| r.contains(x, y)) {
                self.close_find();
            } else if layout.find_next.is_some_and(|r| r.contains(x, y)) {
                self.find_step(true);
            } else if layout.find_prev.is_some_and(|r| r.contains(x, y)) {
                self.find_step(false);
            } else {
                self.address.blur();
                if let Some(f) = self.find.as_mut() {
                    if !f.field.focused() {
                        f.field.focus_all();
                    }
                }
                self.frame_dirty = true;
            }
            return;
        }
        // The ways out of a page that stopped.
        if layout.reload_page.is_some_and(|r| r.contains(x, y)) {
            self.reload();
            return;
        }
        if layout.clear_storage.is_some_and(|r| r.contains(x, y)) {
            self.ask_clear_storage();
            return;
        }
        if let Some(r) = layout.external {
            if r.contains(x, y) {
                let url = self.tabs.get(self.active).and_then(|t| match &t.state {
                    State::Failed(e) => e.external_url().map(str::to_string),
                    _ => None,
                });
                if let Some(u) = url {
                    self.open_external(&u);
                }
                return;
            }
        }
        // An empty tab's shortcuts and its field; not while the login form
        // has the keys.
        let welcome = !self.form_open();
        if let Some(i) = layout
            .shortcuts
            .iter()
            .position(|r| welcome && r.contains(x, y))
        {
            self.open_shortcut(i);
            return;
        }
        if welcome && layout.welcome_field.is_some_and(|r| r.contains(x, y)) {
            if !self.address.focused() {
                self.address.focus_all();
            }
            self.frame_dirty = true;
            return;
        }
        if layout.address.contains(x, y) {
            let offset = self.address_offset_at(x);
            if self.address.focused() {
                self.address.focus_at(offset);
            } else {
                self.address.focus_all();
            }
            self.frame_dirty = true;
            return;
        }
        if self.address.focused() {
            self.address.blur();
            self.frame_dirty = true;
        }
    }

    /// The byte offset in the shown address nearest to window x.
    fn address_offset_at(&mut self, x: f32) -> usize {
        let text = self.address.text().to_string();
        let rel = x - self.layout.address_text_x + self.layout.address_shift;
        let style = self.styles.address();
        let mut best = (0usize, f32::MAX);
        for (i, _) in text
            .char_indices()
            .chain(std::iter::once((text.len(), ' ')))
        {
            let cx = self.chrome_text.caret(style, &text, i).map_or(0.0, |c| c.0);
            let d = (cx - rel).abs();
            if d < best.1 {
                best = (i, d);
            }
        }
        best.0
    }

    /// Scrolling over the window.
    pub fn scroll(&mut self, dx: f32, dy: f32, lines: bool) {
        if self.lock.is_some() && self.pointer_locked() {
            self.send_page_event(
                event::SCROLL,
                x100(dx),
                x100(dy),
                i32::from(lines),
                self.modifiers,
            );
            return;
        }
        let (x, y) = self.pointer;
        if self.layout.devtools.is_some_and(|r| r.contains(x, y)) {
            let n = if lines { dy } else { dy / devtools::LINE_H };
            let total = self.devtools_lines().len();
            if let Some(d) = self.devtools.as_mut() {
                let by = n.round() as i64;
                d.scroll = (d.scroll as i64 + by).clamp(0, total.saturating_sub(1) as i64) as usize;
            }
            self.frame_dirty = true;
            return;
        }
        if self.layout.sound.is_some_and(|r| r.contains(x, y)) {
            // A touchpad says a little at a time.
            self.sound_turned -= dy * if lines { 10.0 } else { 0.5 };
            let by = self.sound_turned.trunc();
            self.sound_turned -= by;
            self.turn_sound(by as i32);
            return;
        }
        if self.page_point(x, y).is_some() {
            self.send_page_event(
                event::SCROLL,
                x100(dx),
                x100(dy),
                i32::from(lines),
                self.modifiers,
            );
        }
    }

    /// A key (USB HID `code`) went down or up. Returns true when the shell
    /// consumed it; otherwise it went to the page.
    pub fn key(&mut self, code: i32, down: bool, modifiers: i32, repeat: bool) -> bool {
        self.watch_row();
        let synthetic = self.synthetic;
        if !synthetic {
            self.modifiers = modifiers;
        }
        // Escape lets go of the lock, and the key and its release are the
        // shell's (SPEC-E.2.4): a page can neither stop it nor see it.
        if code == vy_abi::key::ESCAPE {
            if down && self.lock.is_some() {
                self.escape_held = true;
                self.release_lock(vy_abi::lock::BY_USER);
                return true;
            }
            if self.escape_held {
                if !down {
                    self.escape_held = false;
                }
                return true;
            }
        }
        match code {
            // What the window system makes up when the window loses or
            // gains the focus says nothing of the user's hands
            // (granskning 0056, fynd 2).
            _ if synthetic => {}
            hid::CTRL_LEFT => self.ctrl_keys.0 = down,
            hid::CTRL_RIGHT => self.ctrl_keys.1 = down,
            // A Ctrl key let up while the window was away: no Ctrl is
            // held now, whatever the shell saw go down.
            _ if modifiers & modifier::CTRL == 0 => self.ctrl_keys = (false, false),
            _ => {}
        }
        let alt = modifiers & modifier::ALT != 0;
        // Ctrl with Alt is AltGr on Windows and X11 (a character, not a
        // shortcut: AltGr+0 is `}` and AltGr+`+` is `\` on a Swedish
        // keyboard); Meta is Cmd on macOS.
        let ctrl = modifiers & modifier::CTRL != 0 && !alt || modifiers & modifier::META != 0;
        // The right Ctrl key by itself is the page's while the page has
        // the keyboard: a game for two at one keyboard has one player's
        // jump on it and the other's hand on W, A, S and D, and Ctrl+W
        // would close the tab under them. With it alone held, the shell's
        // own commands are off: the tabs, the address and find fields,
        // the zoom, and select all (A is a key of the game). Copy, cut
        // and paste are a Ctrl's whichever it is (SPEC-8.2.4): none of
        // them is a key of the game. The left Ctrl, both together, and a
        // Ctrl the shell never saw go down make every shortcut as ever,
        // and so does the right one where text is typed: in the address
        // field, the find field and a field of the page.
        let typing = self.address.focused()
            || self.find_focused()
            || self.panel_typing()
            || self.focus_in_field();
        let right_alone = self.ctrl_keys == (false, true) && !typing;
        // While the mouse is locked a key pressed with Ctrl is the
        // page's, whichever Ctrl it is (SPEC-F.3.1): a game has duck or
        // walk on Ctrl and the player's other fingers on W, A, S and D,
        // and Ctrl+W would close the tab under them. The shell makes no
        // command of its own of such a key until the lock is let go,
        // which Escape always does (SPEC-E.2.4). The one that stays is
        // the key that silences the tab (SPEC-F.2.8): under the lock the
        // shell's own surface takes no clicks, so it is the only way.
        //
        // It is the Ctrl keys that are the page's, not Meta: Cmd on a Mac
        // is no key of a game, and its commands are the shell's under
        // the lock as ever (SPEC-11.3.7). And a Ctrl that was down when
        // the lock was let go stays the page's until it comes up: the
        // player who ducks when the page opens its shop, or presses
        // Escape, does not close the tab with the next step.
        if modifiers & modifier::CTRL == 0 && !synthetic {
            self.ctrl_from_lock = false;
        }
        let meta = modifiers & modifier::META != 0;
        let pages = (self.lock.is_some() || self.ctrl_from_lock) && !meta;
        if pages && ctrl && code == hid::M && down {
            // The press is the shell's; the release goes the way of
            // every release, so that a key the page saw go down without
            // Ctrl is one it sees come up.
            if !repeat {
                // With Shift too: a player who runs holds it (0194:7).
                self.toggle_sound();
            }
            return true;
        }
        let ctrl = ctrl && !pages;
        let command = ctrl && (!right_alone || modifiers & modifier::META != 0) && !synthetic;
        let shift = modifiers & modifier::SHIFT != 0;
        if down {
            match (code, command, alt) {
                (hid::L, true, _) => {
                    self.blur_find();
                    self.close_panel();
                    self.address.focus_all();
                    self.frame_dirty = true;
                    return true;
                }
                (hid::F, true, _) => {
                    self.open_find();
                    return true;
                }
                (hid::F12, _, _) => {
                    self.toggle_devtools();
                    return true;
                }
                (hid::T, true, _) => {
                    self.close_panel();
                    self.open_tab(None);
                    self.address.focus_all();
                    self.frame_dirty = true;
                    return true;
                }
                (hid::W, true, _) => {
                    if let Some(id) = self.active_tab() {
                        // Ctrl is a key of a game, Cmd is not: only Ctrl+W
                        // is asked for again (SPEC-11.3.7).
                        let by_ctrl = modifiers & modifier::META == 0;
                        let held_lock = self.tab(id).is_some_and(|t| t.held_lock);
                        // A held key is one press: its repeats neither
                        // ask nor close (granskning 0056, fynd 1).
                        if by_ctrl && held_lock && repeat {
                            return true;
                        }
                        if by_ctrl && self.close_asks_again(id) {
                            // The panel gives way: what the shell
                            // says now stands in the row under it.
                            self.close_panel();
                        } else {
                            self.close_tab(id);
                        }
                    }
                    return true;
                }
                (key::TAB, true, _) => {
                    self.switch_tab(!shift);
                    return true;
                }
                (hid::F5, _, _) => {
                    self.reload();
                    return true;
                }
                (hid::F11, _, _) => {
                    // The user's press, not one the window system made up
                    // (granskning 0073:6).
                    if !repeat && !synthetic {
                        self.toggle_fullscreen();
                    }
                    return true;
                }
                // Only while there is something to turn up or down.
                (hid::COMMA | hid::PERIOD, true, _) if shift && self.sound_shown.is_some() => {
                    self.turn_sound(if code == hid::COMMA { -10 } else { 10 });
                    return true;
                }
                (hid::M, true, _) => {
                    // Once for each press: a key held down repeats, and
                    // the repeats are the client's and do nothing.
                    if !repeat && shift {
                        self.toggle_listening();
                    } else if !repeat {
                        self.toggle_sound();
                    }
                    return true;
                }
                (hid::LEFT, _, true) => {
                    self.back();
                    return true;
                }
                (hid::RIGHT, _, true) => {
                    self.forward();
                    return true;
                }
                (hid::EQUAL | hid::KP_PLUS, true, _) => {
                    self.zoom_step(1);
                    return true;
                }
                (hid::MINUS | hid::KP_MINUS, true, _) => {
                    self.zoom_step(-1);
                    return true;
                }
                (hid::DIGIT0 | hid::KP_0, true, _) => {
                    self.zoom_step(0);
                    return true;
                }
                _ => {}
            }
        }
        if down && !ctrl && self.welcome_key(code, shift) {
            return true;
        }
        if self.address.focused() {
            if down {
                self.address_key(code, ctrl, shift);
            }
            return true;
        }
        if self.find_focused() {
            if down {
                self.find_key(code, ctrl, shift);
            }
            return true;
        }
        if !down {
            if let Some(at) = self.form_keys.iter().position(|k| *k == code) {
                // The release of a key that went down in the form.
                self.form_keys.swap_remove(at);
                return true;
            }
        }
        if self.form_open() {
            // Every key is the form's while it is open, the releases
            // too: nothing of a password reaches a page.
            if down {
                if !self.form_keys.contains(&code) {
                    self.form_keys.push(code);
                }
                if self.panel_typing() {
                    self.panel_key(code, ctrl, shift);
                } else if code == key::ESCAPE {
                    self.close_panel();
                }
            }
            return true;
        }
        if down && code == key::ESCAPE && self.panel.is_some() && self.lock.is_none() {
            // Escape closes the panel also when no field has the keys.
            self.close_panel();
            return true;
        }
        if down && ctrl && !alt {
            match code {
                // Paste: the clipboard reaches the page as typed text.
                hid::V => {
                    self.paste_into_page();
                    return true;
                }
                // Select all: every text node of the page (SPEC-10.2.2),
                // unless a field has focus (its own select-all), or the
                // page has no text.
                hid::A if command && !self.focus_in_field() && self.select_all() => return true,
                // Copy or cut: the host's selection when there is one
                // (SPEC-10.2.2; text in the page cannot be cut, so Ctrl+X
                // copies it), else a copy gesture for the page (SPEC-8.2.4).
                hid::C | hid::X => {
                    // Ctrl+C after a press in a letter is the client's, its
                    // release too (SPEC-K.4.3); but a C whose press the
                    // page has seen stays the page's, so that it sees the
                    // release (granskning 0142, fynd C).
                    let seen = repeat && !self.form_keys.contains(&code);
                    if code == hid::C && !seen && self.copy_letter_selection() {
                        if !self.form_keys.contains(&code) {
                            self.form_keys.push(code);
                        }
                        return true;
                    }
                    let text = self.selected_text();
                    if !text.is_empty() {
                        self.config.clipboard.write(&text);
                        return true;
                    }
                    self.copy_gesture(code, modifiers, repeat);
                    return false;
                }
                _ => {}
            }
        }
        if down && code == key::ESCAPE {
            // Escape clears the selection and still reaches the page
            // (SPEC-10.3.1).
            self.clear_selection();
        }
        let kind = if down { event::KEY_DOWN } else { event::KEY_UP };
        self.send_page_event(kind, code, modifiers, i32::from(repeat && down), 0);
        false
    }

    /// The host's selection in the active page as the clipboard gets it
    /// (SPEC-10.2.2): the logical strings of the selected text nodes, in
    /// document order, `\n` between nodes; empty when nothing is selected.
    pub fn selected_text(&self) -> String {
        self.tabs
            .get(self.active)
            .map(|t| selection::selected_text(&t.sem, &t.selection))
            .unwrap_or_default()
    }

    /// The active page's selection.
    pub fn selection(&self) -> Selection {
        self.tabs
            .get(self.active)
            .map(|t| t.selection.clone())
            .unwrap_or_default()
    }

    /// Forget the active page's selection.
    pub fn clear_selection(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            if tab.sealed.as_mut().is_some_and(|s| s.unselect()) {
                brev::sealed_redraw(tab);
                self.frame_dirty = true;
            }
            if tab.selection != Selection::default() {
                tab.selection.clear();
                self.frame_dirty = true;
            }
        }
    }

    /// Select every text node of the active page (Ctrl+A); false when it
    /// has none.
    pub fn select_all(&mut self) -> bool {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return false;
        };
        let all = selection::all(&tab.sem);
        if all.is_empty() {
            return false;
        }
        tab.selection = all;
        // The latest selection is the one Ctrl+C copies (SPEC-K.4.3).
        if tab.sealed.as_mut().is_some_and(|s| s.unselect()) {
            brev::sealed_redraw(tab);
        }
        self.frame_dirty = true;
        true
    }

    /// True when the node with keyboard focus is a text field, whose own
    /// keys Ctrl+A belongs to.
    fn focus_in_field(&self) -> bool {
        self.tabs.get(self.active).is_some_and(|t| {
            t.focus.is_some_and(|f| {
                t.sem
                    .iter()
                    .any(|n| n.id == f && n.role == vy_abi::role::TEXTBOX)
            })
        })
    }

    /// The primary button went down or up at page point `(px, py)`: a
    /// press on a text node starts a selection there (Shift extends the
    /// one there is), a press anywhere else clears it; the release ends
    /// the drag. The page gets the pointer events all the same.
    fn select_press(&mut self, down: bool, px: f32, py: f32) {
        let shift = self.modifiers & modifier::SHIFT != 0;
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        let before = tab.selection.clone();
        if !down {
            tab.selection.dragging = false;
            if tab.selection.is_empty() {
                tab.selection.clear();
            }
        } else if shift && tab.selection.anchor.is_some() {
            tab.selection.focus = caret_at(tab, px, py, true).or(tab.selection.focus);
            tab.selection.dragging = true;
        } else if let Some(c) = caret_at(tab, px, py, false) {
            tab.selection = Selection {
                anchor: Some(c),
                focus: Some(c),
                dragging: true,
            };
        } else {
            tab.selection.clear();
        }
        if tab.selection != before {
            self.frame_dirty = true;
        }
    }

    /// The pointer moved to page point `(px, py)`: a drag moves the
    /// selection's focus to the text under it, or the nearest.
    fn select_drag(&mut self, px: f32, py: f32) {
        let held = self.buttons & vy_abi::button::mask(vy_abi::button::PRIMARY) != 0;
        if held {
            self.letter_select(event::POINTER_MOVE, (px, py));
        }
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        if !(tab.selection.dragging && held) {
            return;
        }
        if let Some(c) = caret_at(tab, px, py, true) {
            if tab.selection.focus != Some(c) {
                tab.selection.focus = Some(c);
                self.frame_dirty = true;
            }
        }
    }

    /// Ctrl+V with keyboard focus in the page: the clipboard's text goes
    /// to the page as `TEXT_INPUT`, exactly as if typed (SPEC-5.1.6), in
    /// chunks of `clipboard::PASTE_CHUNK_BYTES` with `\n` line endings;
    /// the page routes it to its focused field. No capability is
    /// involved: it is the user's input.
    fn paste_into_page(&mut self) {
        let Some(text) = self.config.clipboard.read() else {
            return;
        };
        let now = self.now_ms();
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        if !tab.running() {
            return;
        }
        if tab.keys_kept
            || (tab.sealed.is_some() && self.sealed_input(vy_sealed::Input::Text(&text)))
        {
            return;
        }
        if self.paste_withheld(&text, "paste") {
            return;
        }
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        for chunk in clipboard::paste_chunks(&text) {
            tab.send(&ToTab::TextInput {
                text: chunk,
                clock_ms: now,
            });
        }
        tab.tick_due = true;
    }

    /// Ctrl+C or Ctrl+X with keyboard focus in the page: the key goes to
    /// the page as `KEY_DOWN`, and a `clipboard_write` while the page
    /// handles it succeeds without the capability (SPEC-8.2.4), once.
    fn copy_gesture(&mut self, code: i32, modifiers: i32, repeat: bool) {
        let now = self.now_ms();
        if let Some(tab) = self.tabs.get_mut(self.active) {
            if tab.running() {
                tab.copy_gesture_ms = Some(now);
                tab.send(&ToTab::CopyGesture);
            }
        }
        self.send_page_event(event::KEY_DOWN, code, modifiers, i32::from(repeat), 0);
    }

    // ---- accessibility (SPEC-10.2.1) -------------------------------------

    /// What the accessibility tree is made from now: the window, the
    /// address field, and the active page's tree and focus.
    pub fn a11y_snapshot(&self) -> a11y::Snapshot {
        let tab = self.tabs.get(self.active);
        let running = tab.filter(|t| t.state == State::Running);
        let welcome = self.welcome_shown();
        a11y::Snapshot {
            title: self.title(),
            width: self.width,
            height: self.height,
            scale: self.scale,
            address_rect: self.layout.address,
            address: self.address.text().to_string(),
            address_focused: self.address.focused(),
            page: self.layout.page,
            zoom: tab.map_or(1.0, |t| t.zoom),
            page_title: tab
                .map(|t| {
                    if t.title.is_empty() {
                        t.display.clone()
                    } else {
                        t.title.clone()
                    }
                })
                .unwrap_or_default(),
            sem: if welcome {
                self.welcome_nodes()
            } else {
                running.map(|t| t.sem.clone()).unwrap_or_default()
            },
            focus: if welcome {
                self.welcome.map(|i| i as i32 + 1)
            } else {
                running.and_then(|t| t.focus)
            },
            inaccessible: running.is_some_and(|t| t.has_tree == Some(false)),
        }
    }

    /// Do what an assistive technology asked (SPEC-10.2.1); false when it
    /// is not something the shell does (`SetValue`: the page owns its
    /// values) or the node is not there.
    pub fn a11y_action(&mut self, req: &accesskit::ActionRequest) -> bool {
        match a11y::request(req) {
            a11y::Request::FocusAddress => {
                self.blur_find();
                self.close_panel();
                self.address.focus_all();
                self.frame_dirty = true;
                true
            }
            a11y::Request::Focus(id) => self.focus_node(id),
            a11y::Request::Click(id) => self.activate_node(id),
            a11y::Request::Unsupported => false,
        }
    }

    /// Move the host's keyboard focus to node `id` of the active page the
    /// way Tab moves it (SPEC-10.3.1): `FOCUS` out for the node that had
    /// it and in for this one, both with `c = 1`; the tab's runtime takes
    /// a delivered `FOCUS` as its own focus too. Only a focusable node
    /// (SPEC-10.3.2); keys go to the page afterwards.
    pub fn focus_node(&mut self, id: i32) -> bool {
        // Nothing reaches a page while the login form is open, whoever
        // asks (review 0071:6).
        if self.form_open() {
            return false;
        }
        if let Some(i) = self.welcome_node(id) {
            self.address.blur();
            self.welcome = Some(i);
            self.frame_dirty = true;
            return true;
        }
        let now = self.now_ms();
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return false;
        };
        let focusable = tab
            .sem
            .iter()
            .any(|n| n.id == id && vy_abi::role::is_focusable(n.role));
        if !tab.running() || !focusable {
            return false;
        }
        if tab.focus != Some(id) {
            let focus = |a: i32, b: i32| ToTab::Event {
                kind: event::FOCUS,
                a,
                b,
                c: 1,
                d: 0,
                clock_ms: now,
            };
            if let Some(old) = tab.focus {
                tab.send(&focus(old, 0));
            }
            tab.send(&focus(id, 1));
            tab.focus = Some(id);
            tab.tick_due = true;
        }
        self.address.blur();
        self.blur_find();
        self.frame_dirty = true;
        true
    }

    /// Press and release the primary button at the centre of node `id` of
    /// the active page, an assistive technology's click: the page gets
    /// `POINTER_DOWN` and `POINTER_UP` there (and with them the focus
    /// change a press makes, SPEC-10.3.1), and a link the page registered
    /// under that point is followed as for a click.
    pub fn activate_node(&mut self, id: i32) -> bool {
        if self.form_open() {
            return false;
        }
        if let Some(i) = self.welcome_node(id) {
            self.open_shortcut(i);
            return true;
        }
        let Some(tab) = self.tabs.get(self.active) else {
            return false;
        };
        let Some(n) = tab.sem.iter().find(|n| n.id == id) else {
            return false;
        };
        if !tab.running() || !(n.x.is_finite() && n.y.is_finite()) {
            return false;
        }
        let (cx, cy) = (n.x + n.w / 2.0, n.y + n.h / 2.0);
        let link = tab.link_at(cx, cy).map(|l| l.url.clone());
        let primary = vy_abi::button::PRIMARY;
        self.send_page_event(event::POINTER_DOWN, x100(cx), x100(cy), primary, 0);
        self.send_page_event(event::POINTER_UP, x100(cx), x100(cy), primary, 0);
        if let Some(url) = link {
            self.follow_link(&url);
        }
        true
    }

    /// The chrome's display list for the current state (SPEC-9.6.1).
    pub fn chrome_display_list(&mut self) -> Vec<u8> {
        self.draw_chrome().0
    }

    // ---- devtools (F12, SPEC-11.4.1) --------------------------------------

    /// Open or close the devtools panel; the page area narrows or widens
    /// and the page gets its new size.
    pub fn toggle_devtools(&mut self) {
        self.devtools = match self.devtools.take() {
            Some(_) => None,
            None => Some(Devtools {
                pane: Pane::DisplayList,
                scroll: 0,
                selected_op: None,
                status: String::new(),
                note: String::new(),
                hits: Vec::new(),
                cache: None,
            }),
        };
        self.relayout();
        self.show_active();
        self.frame_dirty = true;
    }

    /// The open pane, while the panel is open.
    pub fn devtools_pane(&self) -> Option<Pane> {
        self.devtools.as_ref().map(|d| d.pane)
    }

    /// Show `pane`.
    pub fn set_devtools_pane(&mut self, pane: Pane) {
        if let Some(d) = self.devtools.as_mut() {
            if d.pane != pane {
                d.pane = pane;
                d.scroll = 0;
            }
        }
        self.frame_dirty = true;
    }

    /// The panel's hit rectangles as last drawn, in window coordinates.
    pub fn devtools_hits(&self) -> Vec<(Rect, chrome::DevHit)> {
        self.devtools
            .as_ref()
            .map(|d| d.hits.clone())
            .unwrap_or_default()
    }

    /// Where recordings go: `recordings` in the data directory.
    pub fn recordings_dir(&self) -> PathBuf {
        self.config.data_dir.join("recordings")
    }

    /// The open pane's lines for the active tab.
    pub fn devtools_lines(&self) -> Vec<devtools::Line> {
        let Some(d) = &self.devtools else {
            return Vec::new();
        };
        let tab = self.tabs.get(self.active);
        match d.pane {
            Pane::DisplayList => devtools::display_list_lines(
                tab.map_or(&[][..], |t| &t.display_list),
                d.selected_op,
            ),
            Pane::Pace => devtools::pace_lines(&self.pace_lines()),
            Pane::Semantic => {
                devtools::tree_lines(tab.map_or(&[][..], |t| &t.sem), tab.and_then(|t| t.focus))
            }
            Pane::Log => {
                let logs: Vec<(u64, String)> = tab
                    .map(|t| t.logs.iter().cloned().collect())
                    .unwrap_or_default();
                devtools::log_lines(&logs)
            }
            Pane::Recording => devtools::recording_lines(
                tab.and_then(|t| t.record.as_deref()),
                self.config.exe.is_some()
                    && tab.is_some_and(|t| t.running() && t.source.is_some() && t.replay.is_none()),
                &devtools::list_recordings(&self.recordings_dir()),
                &d.status,
            ),
            Pane::Studio => devtools::studio_lines(
                self.live_reload,
                self.code_cache.is_some(),
                tab.and_then(|t| t.origin.as_deref()),
                &d.note,
            ),
        }
    }

    /// Do what a line of the panel says.
    pub fn devtools_run(&mut self, cmd: Command) {
        match cmd {
            Command::SelectOp(i) => {
                if let Some(d) = self.devtools.as_mut() {
                    d.selected_op = (d.selected_op != Some(i)).then_some(i);
                }
            }
            Command::StartRecording => self.start_recording(),
            Command::StopRecording => self.stop_recording(),
            Command::Replay(path) => {
                self.open_replay(path);
            }
            Command::ToggleLiveReload => {
                self.live_reload = !self.live_reload;
                self.next_live_check = self.now_ms();
            }
            Command::OpenStudio => {
                if let Ok(source) = Source::parse(devtools::STUDIO_ADDRESS) {
                    self.open_tab(Some(source));
                }
            }
            Command::ClearStorage => self.ask_clear_storage(),
            Command::ClearCache => {
                let note = match self.clear_code_cache() {
                    Some(1) => "Kompileringscachen rensad: 1 post borttagen.".into(),
                    Some(n) => format!("Kompileringscachen rensad: {n} poster borttagna."),
                    None => "Ingen kompileringscache i den här körningen.".into(),
                };
                if let Some(d) = self.devtools.as_mut() {
                    d.note = note;
                }
            }
        }
        self.frame_dirty = true;
    }

    /// The user chose "Rensa sidans lagring" for the active tab: ask
    /// before doing it, with the question in the shell's row that
    /// capabilities are asked with, armed the same way
    /// (`DIALOG_ARM_MS`). Nothing for a page without an origin, which
    /// has nothing saved.
    pub fn ask_clear_storage(&mut self) {
        let now = self.now_ms();
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        if tab.origin.is_none() || tab.clear_ask {
            return;
        }
        tab.clear_ask = true;
        tab.ask_shown(now);
        self.relayout();
        self.frame_dirty = true;
    }

    /// Remove everything the origin of tab `id`'s page has saved with the
    /// client (SPEC-5.2.9) and load its pages again (granskning 0013: a
    /// page that cannot get past what it saved itself has no other way
    /// out). Done here, in the main process, on the origin's file
    /// (SPEC-9.5.2); no tab process is asked. Every tab of the origin
    /// starts over, since a page still running would save its own copy
    /// again when it is let go of, and what the processes let go of
    /// answer with is not saved: it is what is being cleared.
    fn clear_storage(&mut self, id: TabId) {
        let Some(origin) = self.tab(id).and_then(|t| t.origin.clone()) else {
            return;
        };
        let pages: Vec<(TabId, Source)> = self
            .tabs
            .iter()
            .filter(|t| t.origin.as_deref() == Some(origin.as_str()))
            .filter_map(|t| Some((t.id, t.source.clone()?)))
            .collect();
        for (tab, source) in &pages {
            self.navigate_tab(*tab, source.clone(), false);
        }
        for r in &mut self.retired {
            if r.origin == origin {
                r.discard = true;
            }
        }
        // Nothing is persisted headless: there is no file to remove.
        let removed = if self.config.headless {
            Ok(())
        } else {
            storage::save(&self.config.data_dir.join("storage"), &origin, &[])
        };
        let note = match &removed {
            Ok(()) if pages.len() == 1 => {
                format!("Lagringen för {origin} rensad; sidan laddas om.")
            }
            Ok(()) => format!(
                "Lagringen för {origin} rensad; {} flikar laddas om.",
                pages.len()
            ),
            Err(e) => format!("Lagringen för {origin} kunde inte rensas: {e}"),
        };
        for (tab, _) in &pages {
            if let Some(tab) = self.tab_mut(*tab) {
                tab.log(match &removed {
                    Ok(()) => {
                        format!("[host info] storage of {origin} cleared at the user's request")
                    }
                    Err(e) => format!("[host] storage of {origin} not cleared: {e}"),
                });
            }
        }
        if let Some(d) = self.devtools.as_mut() {
            d.note = note;
        }
        self.frame_dirty = true;
    }

    /// Empty the compilation cache (devtools, "Rensa cache"; granskning
    /// 0014:1): every kept entry is removed, so every module compiles at
    /// its next load, and the entries removed are counted. A load that is
    /// still unanswered was started with the cache as it was: what its
    /// process reports is no longer counted, so nothing from before the
    /// clearing comes back. `None` when the shell has no cache. The
    /// content caches of `vy-proto` (packages, HTTP) and the pinned keys
    /// are not touched.
    pub fn clear_code_cache(&mut self) -> Option<usize> {
        let cache = self.code_cache.as_ref()?;
        for tab in &mut self.tabs {
            if tab.code.as_ref().is_some_and(|c| c.reported.is_none()) {
                tab.code = None;
            }
        }
        Some(cache.clear())
    }

    fn set_devtools_status(&mut self, status: String) {
        if let Some(d) = self.devtools.as_mut() {
            d.status = status;
        }
    }

    /// Record the active tab's session (SPEC-11.4.1): the page is loaded
    /// again in a new process whose every inbound frame the main process
    /// also writes to the file, so it holds the whole stream from the load
    /// on. The tab process is locked down as always (SPEC-9.1.3).
    fn start_recording(&mut self) {
        let dir = self.recordings_dir();
        let Some(id) = self.active_tab() else {
            return;
        };
        let source = self.tab(id).and_then(|t| t.source.clone());
        let (Some(source), true) = (source, self.config.exe.is_some()) else {
            self.set_devtools_status("Inspelning kräver en sida i en egen flikprocess.".into());
            return;
        };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.set_devtools_status(format!("Kan inte skapa {}: {e}", dir.display()));
            return;
        }
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let mut path = dir.join(format!("vy-{secs}-{id}.vyrec"));
        let mut n = 1;
        while path.exists() {
            path = dir.join(format!("vy-{secs}-{id}-{n}.vyrec"));
            n += 1;
        }
        if let Some(tab) = self.tab_mut(id) {
            tab.record = Some(path.clone());
        }
        self.set_devtools_status(format!("Spelar in till {}", path.display()));
        self.navigate_tab(id, source, false);
    }

    /// Stop recording: the file is complete.
    fn stop_recording(&mut self) {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        let Some(path) = tab.record.take() else {
            return;
        };
        if let Some(conn) = &tab.conn {
            conn.stop_recording();
        }
        self.set_devtools_status(format!("Sparad: {}", path.display()));
    }

    /// The file the active tab records to, while it does.
    pub fn recording(&self) -> Option<PathBuf> {
        self.tabs.get(self.active).and_then(|t| t.record.clone())
    }

    /// Replay a recording in a new tab (SPEC-11.4.1): the main process
    /// reads the file and sends its frames, as the whole inbound stream,
    /// to a new locked-down tab process, which produces the session's
    /// frames again; the last one stays.
    pub fn open_replay(&mut self, path: PathBuf) -> Option<TabId> {
        let Some(exe) = self.config.exe.clone() else {
            self.set_devtools_status("Uppspelning kräver en flikprocess.".into());
            return None;
        };
        let id = self.open_tab(None);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let generation = self.tab(id).map_or(0, |t| t.generation) + 1;
        let forward = self.sink_for(generation);
        let tab = find_tab(&mut self.tabs, id)?;
        tab.generation = generation;
        tab.display = name.clone();
        tab.title = format!("Uppspelning: {name}");
        tab.replay = Some(path.clone());
        match process::spawn_process(&exe, id, forward, None, Some(&path)) {
            Ok(conn) => {
                tab.conn = Some(conn);
                tab.state = State::Loading;
            }
            Err(e) => tab.state = State::Gone(format!("Uppspelningen kunde inte startas: {e}")),
        }
        self.address.set_committed(&name);
        self.address.blur();
        self.frame_dirty = true;
        Some(id)
    }

    /// A tab's title as the strip shows it.
    pub fn tab_title(&self, id: TabId) -> String {
        self.tab(id).map(|t| t.title.clone()).unwrap_or_default()
    }

    /// True while live reload of localhost pages is on.
    pub fn live_reload(&self) -> bool {
        self.live_reload
    }

    /// Live reload (devtools "Studio"): every `devtools::LIVE_RELOAD_MS`
    /// on the shell's clock, ask the server of each running localhost page
    /// whether it changed, with a conditional GET (SPEC-7.3.2); the loader
    /// answers and [`Shell::handle`] reloads a page that changed. The
    /// window calls this when [`Shell::poll_in`] says it is due.
    pub fn poll(&mut self) {
        self.watch_loads();
        self.ask_for_storage();
        // The words that Ctrl+W again closes the tab go when its time is.
        if let Some((_, at)) = self.close_armed {
            if self.now_ms() - at > CLOSE_AGAIN_MS {
                self.close_armed = None;
                self.frame_dirty = true;
            }
        }
        // And the words that a copied letter was not pasted, and how the
        // user listens.
        let now = self.now_ms();
        if self.listening_ms.is_some_and(|at| now - at > LISTENING_MS) {
            self.listening_ms = None;
            self.frame_dirty = true;
        }
        if self
            .withheld_ms
            .is_some_and(|(_, at, _)| now - at > brev::WITHHELD_MS)
        {
            self.withheld_ms = None;
            self.frame_dirty = true;
        }
        if self.sound_live && self.now_ms() >= self.sound_check {
            // Where no output takes the mix, the clock does (SPEC-F.2.8).
            self.audio.run_to(self.now_ms());
            self.hear();
            self.mark_sound();
        }
        if !self.live_reload {
            return;
        }
        let now = self.now_ms();
        if now < self.next_live_check {
            return;
        }
        self.next_live_check = now + devtools::LIVE_RELOAD_MS;
        for tab in &mut self.tabs {
            let Some(Source::Address(address)) = &tab.source else {
                continue;
            };
            if tab.running() && tab.is_localhost && address.is_localhost() && !tab.check_pending {
                tab.check_pending = true;
                self.loader.send(Job::Check(Check {
                    tab: tab.id,
                    generation: tab.generation,
                    address: address.clone(),
                }));
            }
        }
    }

    /// How long until [`Shell::poll`] has something to do; `None` while
    /// live reload is off and no tab is waiting to be asked for its
    /// storage.
    pub fn poll_in(&self) -> Option<std::time::Duration> {
        let live = self.live_reload.then_some(self.next_live_check);
        // A tab whose last ask is unanswered is asked when the answer
        // comes, which wakes the loop by itself: nothing to wait for.
        let save = self
            .tabs
            .iter()
            .filter(|t| !t.snapshot_asked)
            .filter_map(|t| t.save_at)
            .min();
        // While the shown page sounds, or did a moment ago, look again
        // whether it still does (SPEC-F.2.8).
        let sound = self.sound_live.then_some(self.sound_check);
        let close = self.close_armed.map(|(_, at)| at + CLOSE_AGAIN_MS + 1);
        let withheld = self
            .withheld_ms
            .map(|(_, at, _)| at + brev::WITHHELD_MS + 1);
        let listening = self.listening_ms.map(|at| at + LISTENING_MS + 1);
        let at = [live, save, sound, close, withheld, listening]
            .into_iter()
            .flatten()
            .min();
        let at = at.map(|at| Duration::from_millis((at - self.now_ms()).max(0) as u64));
        [at, self.loads_in()].into_iter().flatten().min()
    }

    /// How long until [`Shell::watch_loads`] has something to look at:
    /// the first load deadline, and on macOS the next look at a loading
    /// process's memory.
    fn loads_in(&self) -> Option<Duration> {
        let now = Instant::now();
        let loading = self
            .tabs
            .iter()
            .filter_map(|t| t.load_sent.map(|sent| (sent, t.load_longer)));
        let deadline = self.load_deadline.and_then(|d| {
            loading
                .clone()
                .map(|(sent, longer)| (sent + d + longer).saturating_duration_since(now))
                .min()
        });
        #[cfg(target_os = "macos")]
        let deadline = [deadline, loading.clone().next().map(|_| MEMORY_WATCH)]
            .into_iter()
            .flatten()
            .min();
        let _ = loading;
        deadline
    }

    /// The load deadline and the memory watch (SPEC-9.3.10). A tab whose
    /// page has been loading for longer than the deadline, or whose process
    /// uses more memory than its page's cap while the page loads where the
    /// system has no limit the shell can set (macOS), has its process
    /// ended, and says why; what it says stays when the process is gone,
    /// and the page can be loaded again. The window calls this when
    /// [`Shell::poll_in`] says it is due; it never waits for a tab.
    pub fn watch_loads(&mut self) {
        let now = Instant::now();
        let deadline = self.load_deadline;
        let mut stopped = false;
        for tab in &mut self.tabs {
            let Some(sent) = tab.load_sent else {
                continue;
            };
            let why = match deadline.map(|d| d + tab.load_longer) {
                Some(d) if now.duration_since(sent) >= d => Some(format!(
                    "{LOAD_STOPPED} {d:?}: checking, compiling and starting the page took longer \
                     than this client allows (SPEC-9.3.10)"
                )),
                _ => over_memory(tab),
            };
            let Some(why) = why else {
                continue;
            };
            tab.log(format!("[host] {why}"));
            tab.load_sent = None;
            tab.load_stop = Some(why.clone());
            tab.state = State::Stopped(why);
            tab.loaded = false;
            tab.tick_pending = false;
            tab.wants_more = false;
            if let Some(conn) = tab.conn.as_mut() {
                conn.kill();
            }
            stopped = true;
        }
        if stopped {
            self.frame_dirty = true;
        }
    }

    /// Set the load deadline (SPEC-9.3.10); `None` waits for every load,
    /// as headless tools do. For drivers and tests.
    pub fn set_load_deadline(&mut self, deadline: Option<Duration>) {
        self.load_deadline = deadline;
    }

    /// Set what a tab's process may use over its page's `memory_max`, for
    /// the loads after this (SPEC-9.3.10). For tests: a cap a test can
    /// reach without taking a gigabyte.
    pub fn set_memory_headroom(&mut self, bytes: usize) {
        self.memory_headroom = bytes;
    }

    /// SPEC-9.5.4: a tab whose process was sent something, so that page
    /// code may have run, is asked for the page's storage
    /// [`STORAGE_SAVE_MS`] later; the tab answers only when the storage
    /// changed, and the answer is saved as a suspend's is. A page nothing
    /// is sent to is not asked, so a resting page stays at rest
    /// (SPEC-13.3.2). Only where storage is saved at all: in a window,
    /// for a page of an origin granted `storage`.
    fn ask_for_storage(&mut self) {
        if self.config.headless {
            return;
        }
        let now = self.now_ms();
        for tab in &mut self.tabs {
            let saves = tab.started
                && tab.conn.is_some()
                && tab.replay.is_none()
                && tab.capabilities().has(cap::STORAGE)
                && tab.origin.as_ref().is_some_and(|o| !o.starts_with("file:"));
            if !saves {
                // `touched` stays: what was sent to a process before its
                // page started (the load, and `vy_init` may store) is
                // asked about once the page has.
                tab.save_at = None;
                continue;
            }
            if tab.touched.replace(false) && tab.save_at.is_none() {
                tab.save_at = Some(now + storage_save_delay_ms(tab.saved_bytes));
            }
            // One ask at a time: the tab answers every ask, and an ask
            // that came due while the last is unanswered goes out when
            // the answer is in. Two open asks would have two answers and
            // no way to tell the second from one nobody asked for
            // (granskning 0017:U1).
            if tab.save_at.is_some_and(|at| now >= at) && !tab.snapshot_asked {
                tab.save_at = None;
                tab.snapshot_asked = true;
                tab.send(&ToTab::SaveStorage);
            }
        }
    }

    /// A live-reload answer: the first sets what the page is; a different
    /// one later reloads the tab.
    fn live_checked(&mut self, id: TabId, generation: u64, result: Result<[u8; 32], String>) {
        let Some(tab) = find_tab(&mut self.tabs, id) else {
            return;
        };
        if tab.generation != generation {
            return;
        }
        tab.check_pending = false;
        let Ok(version) = result else {
            return;
        };
        match tab.live_version {
            None => tab.live_version = Some(version),
            Some(v) if v != version => {
                tab.log("[host info] live reload: the page changed on its server".into());
                if let Some(source) = tab.source.clone() {
                    self.navigate_tab(id, source, false);
                }
            }
            Some(_) => {}
        }
    }

    // ---- find on page (Ctrl+F) -------------------------------------------

    /// Open the find bar, or focus it and select its query.
    pub fn open_find(&mut self) {
        // Not with the account panel, which lies where the bar does:
        // what is typed goes to a field the user can see (review 0070).
        self.close_panel();
        self.address.blur();
        let f = self.find.get_or_insert_with(Find::new);
        f.field.focus_all();
        self.refresh_find();
        self.frame_dirty = true;
    }

    /// Close the find bar; its highlights go with it.
    pub fn close_find(&mut self) {
        if self.find.take().is_some() {
            self.frame_dirty = true;
        }
    }

    /// True while the find bar is open.
    pub fn find_open(&self) -> bool {
        self.find.is_some()
    }

    /// What the find bar's label says ("3 av 7").
    pub fn find_label(&self) -> String {
        self.find
            .as_ref()
            .map(|f| find::label(&f.query(), f.current, f.matches.len()))
            .unwrap_or_default()
    }

    /// The current match and the number of matches.
    pub fn find_status(&self) -> (Option<find::Match>, usize) {
        self.find.as_ref().map_or((None, 0), |f| {
            (
                f.current.and_then(|i| f.matches.get(i).copied()),
                f.matches.len(),
            )
        })
    }

    /// Enter (next) or Shift+Enter (previous) in the find bar, wrapping.
    pub fn find_step(&mut self, forward: bool) {
        let Some(f) = self.find.as_mut() else {
            return;
        };
        f.current = find::step(f.current, f.matches.len(), forward);
        self.find_scroll_start();
        self.frame_dirty = true;
    }

    fn find_focused(&self) -> bool {
        self.find.as_ref().is_some_and(|f| f.field.focused())
    }

    fn blur_find(&mut self) {
        if let Some(f) = self.find.as_mut() {
            f.field.blur();
        }
    }

    /// A key in the focused find bar: Enter and Shift+Enter cycle, Escape
    /// closes, the rest edits the query as in the address bar.
    fn find_key(&mut self, code: i32, ctrl: bool, shift: bool) {
        let Some(f) = self.find.as_mut() else {
            return;
        };
        let field = &mut f.field;
        match code {
            key::ENTER => {
                self.find_step(!shift);
                return;
            }
            key::ESCAPE => {
                self.close_find();
                return;
            }
            hid::LEFT => field.edit(Edit::Left {
                select: shift,
                word: ctrl,
            }),
            hid::RIGHT => field.edit(Edit::Right {
                select: shift,
                word: ctrl,
            }),
            hid::HOME => field.edit(Edit::Home { select: shift }),
            hid::END => field.edit(Edit::End { select: shift }),
            hid::BACKSPACE => field.edit(Edit::Backspace { word: ctrl }),
            hid::DELETE => field.edit(Edit::Delete { word: ctrl }),
            hid::A if ctrl => field.edit(Edit::SelectAll),
            hid::C if ctrl => {
                let selected = field.selected_text().to_string();
                if !selected.is_empty() {
                    self.config.clipboard.write(&selected);
                }
            }
            hid::X if ctrl => {
                let selected = field.selected_text().to_string();
                if !selected.is_empty() {
                    self.config.clipboard.write(&selected);
                    field.insert("");
                }
            }
            hid::V if ctrl => {
                if let Some(paste) = self.config.clipboard.read() {
                    field.insert(clipboard::truncate(
                        &paste,
                        clipboard::MAX_ADDRESS_PASTE_BYTES,
                    ));
                }
            }
            _ => return,
        }
        self.find_edited();
    }

    /// The query may have changed: keep it when the field loses focus,
    /// search again.
    fn find_edited(&mut self) {
        if let Some(f) = self.find.as_mut() {
            let q = f.field.text().to_string();
            f.field.set_committed(&q);
        }
        self.refresh_find();
        self.frame_dirty = true;
    }

    /// Search the active page's tree again when the page drew, the tab
    /// changed or the query did. A new query starts at the first match in
    /// view and scrolls towards it; a new frame of the same page keeps the
    /// current match and continues a scroll under way.
    fn refresh_find(&mut self) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let Some(f) = self.find.as_mut() else {
            return;
        };
        let query = f.query();
        let key = (tab.id, tab.frames, query.clone());
        if f.key.as_ref() == Some(&key) {
            return;
        }
        let fresh = f.key.as_ref().is_none_or(|k| k.0 != key.0 || k.2 != key.2);
        let old = f.current.and_then(|i| f.matches.get(i).copied());
        f.matches = find::search(&tab.sem, &query);
        f.current = if fresh {
            find::first_visible(&tab.sem, &f.matches)
        } else {
            find::carry(old, &f.matches)
        };
        f.key = Some(key);
        let scrolling = f.scrolling;
        self.frame_dirty = true;
        if fresh {
            self.find_scroll_start();
        } else if scrolling {
            self.find_scroll();
        }
    }

    fn find_scroll_start(&mut self) {
        if let Some(f) = self.find.as_mut() {
            f.scroll_steps = 0;
            f.scrolling = true;
        }
        self.find_scroll();
    }

    /// Bring the current match towards the middle of the page area with a
    /// synthetic `SCROLL` (the page owns scrolling and the ABI is frozen):
    /// `dy` is the node's middle minus the viewport's, in logical pixels.
    /// One event per frame the page answers with, at most
    /// `find::MAX_SCROLL_STEPS` per match; a page that does not scroll that
    /// way is left alone after that. A heuristic, documented as such.
    fn find_scroll(&mut self) {
        let page_h = self.layout.page.h;
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if !tab.running() {
            return;
        }
        let view_h = page_h / tab.zoom;
        let Some(f) = self.find.as_mut() else {
            return;
        };
        let node = f
            .current
            .and_then(|i| f.matches.get(i))
            .and_then(|m| tab.sem.get(m.index));
        let dy = match node.and_then(|n| find::scroll_delta(n, view_h)) {
            Some(dy) if f.scrolling && f.scroll_steps < find::MAX_SCROLL_STEPS => dy,
            _ => {
                f.scrolling = false;
                return;
            }
        };
        f.scroll_steps += 1;
        self.send_page_event(event::SCROLL, 0, x100(dy), 0, 0);
    }

    fn address_key(&mut self, code: i32, ctrl: bool, shift: bool) {
        match code {
            key::ENTER => {
                if let Some(text) = self.address.commit() {
                    self.navigate(&text);
                }
            }
            key::ESCAPE => self.address.cancel(),
            hid::LEFT => self.address.edit(Edit::Left {
                select: shift,
                word: ctrl,
            }),
            hid::RIGHT => self.address.edit(Edit::Right {
                select: shift,
                word: ctrl,
            }),
            hid::HOME => self.address.edit(Edit::Home { select: shift }),
            hid::END => self.address.edit(Edit::End { select: shift }),
            hid::BACKSPACE => self.address.edit(Edit::Backspace { word: ctrl }),
            hid::DELETE => self.address.edit(Edit::Delete { word: ctrl }),
            hid::A if ctrl => self.address.edit(Edit::SelectAll),
            hid::C if ctrl => {
                let selected = self.address.selected_text().to_string();
                if !selected.is_empty() {
                    self.config.clipboard.write(&selected);
                }
            }
            hid::X if ctrl => {
                let selected = self.address.selected_text().to_string();
                if !selected.is_empty() {
                    self.config.clipboard.write(&selected);
                    self.address.insert("");
                }
            }
            hid::V if ctrl => {
                if let Some(paste) = self.config.clipboard.read() {
                    self.address.insert(clipboard::truncate(
                        &paste,
                        clipboard::MAX_ADDRESS_PASTE_BYTES,
                    ));
                }
            }
            _ => return,
        }
        self.frame_dirty = true;
    }

    /// Committed text from the keyboard or the IME.
    pub fn text_input(&mut self, text: &str) {
        if self.address.focused() {
            self.address.insert(text);
            self.frame_dirty = true;
            return;
        }
        if self.find_focused() {
            if let Some(f) = self.find.as_mut() {
                f.field.insert(text);
            }
            self.find_edited();
            return;
        }
        if self.form_open() {
            if let Some(panel) = self.panel.as_mut().filter(|p| p.typing()) {
                panel.text(text);
            }
            self.frame_dirty = true;
            return;
        }
        let kept = self.tabs.get(self.active).is_some_and(|t| t.keys_kept);
        if kept || self.sealed_input(vy_sealed::Input::Text(text)) {
            return;
        }
        // A letter the client copied, as an input method's own clipboard
        // gives it back, is no page's (granskning 0134, fynd 2); one
        // character as the user sees it is what a key gives, and stays
        // the user's (granskning 0135, fynd 3).
        if !brev::one_character(text) && self.paste_withheld(text, "text_input") {
            return;
        }
        let now = self.now_ms();
        if let Some(tab) = self.tabs.get_mut(self.active) {
            if tab.running() {
                tab.send(&ToTab::TextInput {
                    text: text.to_string(),
                    clock_ms: now,
                });
                tab.tick_due = true;
            }
        }
    }

    /// The window is closing: every tab leaves, saving its storage on the
    /// way (the tab answers the shutdown with it; see `ToShell::Storage`).
    /// All are let go of at once with one deadline, and each answer is
    /// saved as it comes, so this takes at most one
    /// `process::SHUTDOWN_GRACE` however many tabs there are, and less
    /// when every process leaves in time; processes let go of earlier are
    /// waited for too.
    pub fn shutdown(mut self) {
        let deadline = grace_deadline();
        for mut tab in std::mem::take(&mut self.tabs) {
            retire_process(&mut tab, &mut self.retired, &self.reaper, deadline);
        }
        while self.reaper.pending() > 0 {
            match self
                .inbox_rx
                .recv_timeout(std::time::Duration::from_millis(10))
            {
                Ok(m) => self.handle(m),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        self.reaper.finish();
        self.drain();
    }
}

#[cfg(test)]
impl Shell {
    /// Tab `id` is taken for the replay of a recording from here on, as
    /// far as its sound goes: what it is sent comes from a file and not
    /// from the shell.
    pub(crate) fn as_replay(&mut self, id: TabId) {
        if let Some(tab) = self.tab_mut(id) {
            tab.replay = Some(PathBuf::from("a recording"));
        }
    }

    /// The next page started gets a stand-in for a process that never
    /// answers (`process::stalled`): its load stays unanswered.
    pub(crate) fn stall_next_tab(&mut self) {
        self.stall_next = true;
    }

    /// A new tab whose process is a stand-in that never answers or leaves
    /// until it is killed (`process::stalled`), running a page of its own
    /// origin as far as the shell knows; and the cell that holds the
    /// instant the stand-in is killed.
    pub(crate) fn open_stalled_tab(&mut self) -> (TabId, Arc<std::sync::Mutex<Option<Instant>>>) {
        let id = self.open_tab(None);
        let generation = self.tab(id).map_or(0, |t| t.generation) + 1;
        let (conn, killed) = process::stalled(id, self.sink_for(generation)).unwrap();
        let tab = find_tab(&mut self.tabs, id).unwrap();
        tab.generation = generation;
        tab.origin = Some(format!("vy://stalled-{id}.example"));
        tab.conn = Some(conn);
        tab.state = State::Running;
        tab.loaded = true;
        tab.started = true;
        (id, killed)
    }
}

/// The selection caret for page point `(px, py)` in `tab`: in the text
/// node under it, or with `nearest` the closest one, at glyph granularity
/// where the frame draws the node's text in one run (SPEC-10.2.2).
fn caret_at(tab: &mut Tab, px: f32, py: f32, nearest: bool) -> Option<Caret> {
    let order = selection::order(&tab.sem);
    let i = selection::node_at(&tab.sem, &order, px, py).or_else(|| {
        nearest
            .then(|| selection::nearest(&tab.sem, &order, px, py))
            .flatten()
    })?;
    let runs = selection::runs(&tab.display_list);
    let node = &tab.sem[i];
    let run = selection::run_for(node, &runs);
    let offset = selection::offset_at(&mut tab.text, node, run, px, py);
    Some(Caret {
        id: node.id,
        offset,
    })
}

/// When a process let go of now must have left: `process::SHUTDOWN_GRACE`
/// from now.
fn grace_deadline() -> Instant {
    Instant::now() + process::SHUTDOWN_GRACE
}

/// Let go of `tab`'s process, keeping what its storage answer needs (see
/// [`Retired`]), without waiting (granskning 0006:1). `Shutdown` is the
/// flush: the tab calls `vy_suspend`, answers with [`ToShell::Storage`]
/// and leaves; the reaper ends the process by `deadline` (killing it
/// then), and the answer reaches the inbox whenever it comes. A page of
/// the same origin waits for it ([`Shell::start_page`]), which is how a
/// reload reads what the previous process saved.
fn retire_process(
    tab: &mut Tab,
    retired: &mut VecDeque<Retired>,
    reaper: &process::Reaper,
    deadline: Instant,
) {
    let Some(conn) = tab.conn.take() else {
        return;
    };
    if let Some(origin) = tab.origin.clone() {
        if retired.len() == MAX_RETIRED {
            retired.pop_front();
        }
        retired.push_back(Retired {
            tab: tab.id,
            generation: tab.generation,
            origin,
            storage_granted: tab.capabilities().has(cap::STORAGE),
            quota: tab.storage_quota_bytes,
            discard: !tab.started,
            snapshot_asked: std::mem::take(&mut tab.snapshot_asked),
            seen: std::mem::take(&mut tab.seen),
        });
    }
    reaper.retire(conn, deadline);
}

/// The gamepad between the thread that reads it and the page it is for
/// (SPEC appendix L.33).
#[derive(Default)]
struct PadFor {
    /// The tab whose page may have it.
    tab: Option<TabId>,
    /// Counts the turns: a page's begins when it is shown with focus, or
    /// loaded anew.
    turn: u64,
    /// The state last read.
    now: crate::pad::State,
    /// The buttons that went down since the page was last told.
    pressed: i32,
    /// The state the page was last told.
    told: crate::pad::State,
}

impl PadFor {
    /// The state for the next frame, when the page has another. A button
    /// that went down and up again since the last one is down in this
    /// frame (SPEC-11.3.14).
    fn next(&mut self) -> Option<crate::pad::State> {
        let mut state = self.now;
        state[0] |= std::mem::take(&mut self.pressed);
        if state == self.told {
            return None;
        }
        self.told = state;
        Some(state)
    }

    /// Whether the page is to be told more after the last.
    fn waits(&self) -> bool {
        self.now != self.told
    }

    /// The turn is over; true when the page had the pad at rest.
    fn leave(&mut self) -> bool {
        let at_rest = self.told == [0; 4];
        *self = Self {
            turn: self.turn,
            ..Self::default()
        };
        at_rest
    }
}

/// What a page made for a later minor ABI version than this client's says
/// in place of itself (SPEC-4.3.3): which version it needs and which this
/// client has.
fn needs_newer_client(abi: vy_manifest::AbiVersion) -> String {
    format!(
        "Sidan är gjord för en nyare version av VyberWeb (ABI {abi}; den här klienten har {}.{}). \
         En nyare klient visar sidan själv; det här är vad den visar i stället.",
        vy_abi::ABI_MAJOR,
        vy_abi::ABI_MINOR
    )
}

/// The tab with `id` among `tabs`.
fn find_tab(tabs: &mut [Tab], id: TabId) -> Option<&mut Tab> {
    tabs.iter_mut().find(|t| t.id == id)
}

/// Where the page of `tab` at `zoom` goes in a layered composition of a
/// window at `scale` whose page area is `page`.
fn layer_place(page: Rect, tab: TabId, zoom: f32, scale: f32) -> LayerPlace {
    let (lw, lh, s) = page_size(page, zoom, scale);
    let (width, height) = physical(lw as f32, lh as f32, s);
    let at = (
        (page.x * scale).round() as i64,
        (page.y * scale).round() as i64,
    );
    LayerPlace {
        tab,
        width,
        height,
        scale: s,
        at,
        clip: (
            at.0,
            at.1,
            (page.w * scale).round() as i64,
            (page.h * scale).round() as i64,
        ),
    }
}

/// Where the page went in a layered composition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerPlace {
    /// The tab whose page it is.
    pub tab: TabId,
    /// The page canvas in physical pixels.
    pub width: u32,
    /// See `width`.
    pub height: u32,
    /// The page's scale (the window's times the zoom).
    pub scale: f32,
    /// Top-left of the page canvas in the window, physical pixels.
    pub at: (i64, i64),
    /// The page area (left, top, width, height): nothing of the page
    /// shows outside it (SPEC-9.6.1).
    pub clip: (i64, i64, i64, i64),
}

/// The page for the window to draw under the frame (layer mode).
pub struct PageLayer<'a> {
    /// Changes exactly when the page must be drawn again: tab, frame,
    /// size, scale and decoded images.
    pub version: (TabId, u64, u32, u32, u32, u64),
    /// The display list.
    pub list: &'a [u8],
    /// The tab's text engine (its styles).
    pub text: &'a mut TextEngine,
    /// The tab's decoded resources.
    pub images: &'a ImageCache,
    /// The tab's rasterizer.
    pub raster: &'a mut Renderer,
    /// Where it goes.
    pub place: LayerPlace,
}

/// Why a loading tab's process is stopped for its memory, where the shell
/// watches it (macOS, SPEC-9.3.10): its footprint over the page's cap.
/// Elsewhere the system's own limit ends the process (Linux `RLIMIT_DATA`,
/// the Windows job), and this is `None`.
fn over_memory(tab: &Tab) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let pid = tab.conn.as_ref()?.pid()?;
        let used = crate::sandbox::footprint(pid)?;
        if used as usize > tab.memory_cap {
            return Some(format!(
                "{MEMORY_STOPPED} {} MiB: the tab process used more memory than this client \
                 gives the page ({} MiB, SPEC-9.3.10)",
                used >> 20,
                tab.memory_cap >> 20
            ));
        }
        None
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = tab;
        None
    }
}

/// What a stop means, in plain Swedish, when its reason is one of the
/// client's own time limits (SPEC-5.3.3): the hard limit on a single
/// call, or the suspension after repeated breaches of the frame budget.
/// These are the stops a page can run into on what it saved itself
/// (granskning 0013), so the user is told what happened and what to do,
/// not only the runtime's words; `saves` is whether the page has an
/// origin, and so may have something saved to clear. `None` for any
/// other stop, whose reason is shown as it is.
fn stop_explanation(reason: &str, saves: bool) -> Option<&'static str> {
    if vy_runtime::Error::is_over_budget(reason) {
        Some(if saves {
            "Sidan tog för lång tid på sig och avbröts: ett enda anrop gick över klientens hårda tidsgräns. Det händer när sidan fastnar i en beräkning, ofta på något den själv har sparat. Ladda om sidan; fastnar den igen kan du rensa det den har sparat."
        } else {
            "Sidan tog för lång tid på sig och avbröts: ett enda anrop gick över klientens hårda tidsgräns. Det händer när sidan fastnar i en beräkning. Ladda om sidan för att försöka igen."
        })
    } else if reason.contains("suspended after repeated budget breaches") {
        Some(
            "Sidan gick över sin tidsbudget flera frames i rad och stoppades av klienten. Ladda om sidan för att börja om.",
        )
    } else if reason.starts_with(LOAD_STOPPED) {
        Some(
            "Sidan tog för lång tid att ladda och avbröts: att kontrollera, kompilera och starta den tog längre än klientens tidsgräns. Det händer med en mycket stor eller ovanligt byggd modul. Ladda om sidan för att försöka igen.",
        )
    } else if reason.starts_with(MEMORY_STOPPED) {
        Some(
            "Sidan behövde mer minne för att laddas än klienten ger en flik, sidans eget minne och 1 GB till, och flikprocessen avslutades. Det händer med en mycket stor eller ovanligt byggd modul. Ladda om sidan för att försöka igen.",
        )
    } else if reason.contains(ENDED_LOADING) && aborted(reason) {
        // An allocation over the cap aborts the process (SIGABRT on Unix, a
        // fast fail on Windows), and so would anything else that aborts:
        // what it most often is, not more.
        Some(
            "Flikprocessen avbröts medan sidan laddades, oftast för att sidan behövde mer minne för att laddas än klienten ger en flik, sidans eget minne och 1 GB till. Ladda om sidan för att försöka igen.",
        )
    } else if reason.contains(ENDED_LOADING) {
        Some(
            "Flikprocessen avslutades medan sidan laddades, innan sidan hade startat. Ladda om sidan för att försöka igen.",
        )
    } else {
        None
    }
}

/// Whether a process's exit status (as `ExitStatus` shows it) is an abort:
/// `SIGABRT`, or Windows' fast fail, `0xc0000409`, as Rust's `abort` ends
/// a process there.
fn aborted(status: &str) -> bool {
    status.contains("SIGABRT") || status.contains("0xc0000409")
}

/// Who drew the 3D layer of the tab's last frame, when it had one that
/// was drawn or left out.
fn layer_drawer_of(tab: &Tab) -> Option<LayerDrawer> {
    let info = tab.raster.info();
    match info.layer {
        vy_render::LayerFate::None => None,
        vy_render::LayerFate::LeftOut => Some(LayerDrawer::LeftOut),
        vy_render::LayerFate::TooSlow => Some(LayerDrawer::TooSlow),
        vy_render::LayerFate::Drawn if info.gpu => Some(LayerDrawer::Gpu),
        vy_render::LayerFate::Drawn => Some(LayerDrawer::Cpu),
    }
}

/// Whether the page's last frame left its 3D layer out (SPEC-11.3.4), kept
/// for the chrome and said once a page in the tab's log. True when that
/// changed, and the chrome with it.
fn note_layer_left_out(tab: &mut Tab) -> bool {
    let left_out =
        layer_drawer_of(tab).filter(|d| matches!(d, LayerDrawer::LeftOut | LayerDrawer::TooSlow));
    if left_out.is_some() && !tab.layer_left_out_logged {
        tab.layer_left_out_logged = true;
        let (why, says) = if left_out == Some(LayerDrawer::TooSlow) {
            (
                "is left out: too many of its frames took this GPU more than half a second",
                chrome::TOO_SLOW,
            )
        } else {
            (
                "is left out of frames too heavy to draw without a GPU",
                chrome::NEEDS_GPU,
            )
        };
        tab.log(format!(
            "[host] the page's 3D world {why} (SPEC-11.3.4); the chrome says \"{says}\""
        ));
    }
    std::mem::replace(&mut tab.layer_left_out, left_out) != left_out
}

/// Log a change of the tab's raster path (the fast path gave up).
fn note_raster_change(tab: &mut Tab, before: RasterPath) {
    if tab.raster.path() != before {
        let line = format!("[host] {}", tab.raster.describe());
        tab.log(line);
    }
}

/// The page area's logical size and scale for a tab at `zoom`.
fn page_size(page: Rect, zoom: f32, scale: f32) -> (u32, u32, f32) {
    (
        (page.w / zoom).round().max(1.0) as u32,
        (page.h / zoom).round().max(1.0) as u32,
        scale * zoom,
    )
}

/// A rectangle in page coordinates (the module's logical pixels) as
/// physical window pixels: `(x, y, w, h)`.
fn page_rect_physical(page: Rect, zoom: f32, scale: f32, r: Rect) -> (i64, i64, i64, i64) {
    let x0 = ((page.x + r.x * zoom) * scale).round() as i64;
    let y0 = ((page.y + r.y * zoom) * scale).round() as i64;
    let x1 = ((page.x + r.right() * zoom) * scale).round() as i64;
    let y1 = ((page.y + r.bottom() * zoom) * scale).round() as i64;
    (x0, y0, x1 - x0, y1 - y0)
}

fn x100(v: f32) -> i32 {
    (v * 100.0).round() as i32
}

/// USB HID usage codes the shell's own shortcuts use (`vy_abi::key` has
/// Tab, Enter and Escape).
pub mod hid {
    /// Left Ctrl.
    pub const CTRL_LEFT: i32 = 0xE0;
    /// Right Ctrl.
    pub const CTRL_RIGHT: i32 = 0xE4;
    /// A.
    pub const A: i32 = 0x04;
    /// C.
    pub const C: i32 = 0x06;
    /// F.
    pub const F: i32 = 0x09;
    /// L.
    pub const L: i32 = 0x0F;
    /// M.
    pub const M: i32 = 0x10;
    /// The comma beside it.
    pub const COMMA: i32 = 0x36;
    /// The full stop.
    pub const PERIOD: i32 = 0x37;
    /// T.
    pub const T: i32 = 0x17;
    /// V.
    pub const V: i32 = 0x19;
    /// W.
    pub const W: i32 = 0x1A;
    /// X.
    pub const X: i32 = 0x1B;
    /// 0.
    pub const DIGIT0: i32 = 0x27;
    /// Backspace.
    pub const BACKSPACE: i32 = 0x2A;
    /// Minus.
    pub const MINUS: i32 = 0x2D;
    /// Equal (Plus unshifted).
    pub const EQUAL: i32 = 0x2E;
    /// F5.
    pub const F5: i32 = 0x3E;
    /// F11.
    pub const F11: i32 = 0x44;
    /// F12.
    pub const F12: i32 = 0x45;
    /// Home.
    pub const HOME: i32 = 0x4A;
    /// Delete forward.
    pub const DELETE: i32 = 0x4C;
    /// End.
    pub const END: i32 = 0x4D;
    /// Right arrow.
    pub const RIGHT: i32 = 0x4F;
    /// Left arrow.
    pub const LEFT: i32 = 0x50;
    /// Keypad minus.
    pub const KP_MINUS: i32 = 0x56;
    /// Keypad plus.
    pub const KP_PLUS: i32 = 0x57;
    /// Keypad 0.
    pub const KP_0: i32 = 0x62;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With no ID service chosen, the login form names VyberWeb's own, so
    /// that Brev and Arena's settings work from the start page without a
    /// launcher that sets `VY_ID_SERVICE`. One the user chose, by the
    /// variable or by a login kept from before, wins; a name that is no
    /// plain host is not used.
    #[test]
    fn the_login_form_names_vyberwebs_own_service_when_none_is_chosen() {
        assert_eq!(chosen_service(None), "www.vyber.se");
        assert_eq!(chosen_service(Some(String::new())), DEFAULT_ID_SERVICE);
        assert_eq!(chosen_service(Some(" \n".into())), DEFAULT_ID_SERVICE);
        assert_eq!(chosen_service(Some("a b".into())), DEFAULT_ID_SERVICE);
        assert_eq!(chosen_service(Some("x".repeat(256))), DEFAULT_ID_SERVICE);
        assert_eq!(
            chosen_service(Some("127.0.0.1:8080\n".into())),
            "127.0.0.1:8080"
        );
        assert_eq!(chosen_service(Some("id.example".into())), "id.example");
        // VyberWeb's own is the one its start page leads to.
        assert!(crate::chrome::SHORTCUTS
            .iter()
            .any(|s| s.name == "Brev" && s.address == format!("vy://{DEFAULT_ID_SERVICE}/brev")));
    }

    /// SPEC-5.3.3 (granskning 0013): the stops the client's own time
    /// limits cause are explained in plain Swedish; the texts are the
    /// runtime's and the tab loop's own. Any other stop is shown by its
    /// reason alone.
    #[test]
    fn spec_5_3_3_stops_by_the_budget_are_explained() {
        let aborted = vy_runtime::Error::OverBudget { used_ms: 64 }.to_string();
        let hard = stop_explanation(&aborted, true).expect("the hard limit");
        assert!(hard.starts_with("Sidan tog för lång tid på sig och avbröts"));
        assert!(hard.contains("rensa det den har sparat"));
        // A page without an origin saves nothing: no talk of clearing.
        let local = stop_explanation(&aborted, false).expect("the hard limit");
        assert!(local.starts_with("Sidan tog för lång tid på sig och avbröts"));
        assert!(!local.contains("sparat"), "{local}");
        for suspended in [
            vy_runtime::Error::Suspended.to_string(),
            "module suspended after repeated budget breaches (SPEC-5.3.3)".to_string(),
        ] {
            let soft = stop_explanation(&suspended, true).expect("the suspension");
            assert!(soft.contains("tidsbudget") && soft != hard, "{suspended}");
        }
        // An end while the page loaded (SPEC-9.3.10): an abort, as an
        // allocation over the cap ends it on Linux and Windows, is most
        // often memory; another end is said as what it is.
        for abort in ["signal: 6 (SIGABRT)", "exit code: 0xc0000409"] {
            let r = format!("Flikprocessen avslutades ({abort}). {ENDED_LOADING}");
            assert!(
                stop_explanation(&r, true).unwrap().contains("mer minne"),
                "{r}"
            );
        }
        let r = format!("Flikprocessen avslutades (exit status: 1). {ENDED_LOADING}");
        assert!(
            !stop_explanation(&r, true).unwrap().contains("minne"),
            "{r}"
        );
        for other in [
            vy_runtime::Error::Trap("unreachable".into()).to_string(),
            vy_runtime::Error::Exited(0).to_string(),
            "Flikprocessen avslutades.".to_string(),
            String::new(),
        ] {
            assert_eq!(stop_explanation(&other, true), None, "{other}");
        }
    }

    /// SPEC-5.2.8, SPEC-7.1.3, SPEC-2.1.4: a plain-http request goes only
    /// to the page's own loopback origin, by the runtime's one rule
    /// (`vy_runtime::plain_http_allowed`) applied in the main process: the
    /// page's own loopback origin is reached; a remote page with a loopback
    /// origin in its list and `net` granted never reaches it; a page on
    /// `localhost:8080` never reaches `localhost:8081` (the dev API, which
    /// also wants its run's token); not another name for the same port, not
    /// with userinfo, not from a local file, and nothing at all for an
    /// empty list. The main process refuses the rest with `E_ORIGIN` before
    /// anything reaches the loader.
    #[test]
    fn spec_5_2_8_plain_http_only_to_own_loopback_origin() {
        use vy_runtime::plain_http_allowed;
        // The rule itself, for the three cases.
        assert!(plain_http_allowed(
            "http://localhost:8081",
            "localhost:8081"
        ));
        assert!(!plain_http_allowed("http://localhost:8081", "evil.example"));
        assert!(!plain_http_allowed(
            "http://localhost:8081",
            "localhost:8080"
        ));

        // In the gate, with `net` granted and every origin below listed.
        let mut tab = Tab::new(1, RasterPath::Reference);
        tab.caps = vec![Resolved {
            name: "net",
            granted: true,
            ask: false,
        }];
        tab.net_origins = [
            "http://localhost:8081",
            "http://localhost:9000",
            "http://127.0.0.1:8081",
            "http://127.0.0.1",
            "http://[::1]:7000",
            "https://localhost:8081",
            "https://api.example",
        ]
        .map(String::from)
        .to_vec();
        let refused = Err(vy_abi::err::E_ORIGIN);

        // 1. The page's own loopback origin.
        tab.origin = Some("vy://localhost:8081".into());
        assert_eq!(tab.request_verdict("http://localhost:8081/_dev/x"), Ok(()));
        assert_eq!(tab.request_verdict("http://LOCALHOST:8081"), Ok(()));
        assert_eq!(
            tab.request_verdict("http://localhost:9000/"),
            refused,
            "another local port"
        );
        assert_eq!(
            tab.request_verdict("http://127.0.0.1:8081/"),
            refused,
            "another name"
        );
        assert_eq!(
            tab.request_verdict("http://localhost:8081@evil.example/"),
            refused,
            "userinfo"
        );
        assert_eq!(
            tab.request_verdict("https://localhost:8081/"),
            Ok(()),
            "https is not the plain-http rule"
        );
        tab.origin = Some("vy://[::1]:7000".into());
        assert_eq!(tab.request_verdict("http://[::1]:7000/a"), Ok(()));
        tab.origin = Some("vy://127.0.0.1".into());
        assert_eq!(tab.request_verdict("http://127.0.0.1/"), Ok(()));

        // 2. A remote page never reaches loopback over plain http.
        tab.origin = Some("vy://evil.example".into());
        assert_eq!(tab.request_verdict("http://localhost:8081/secret"), refused);
        assert_eq!(tab.request_verdict("http://127.0.0.1/"), refused);
        assert_eq!(tab.request_verdict("http://evil.example/"), refused);
        assert_eq!(tab.request_verdict("https://api.example/x"), Ok(()));

        // 3. The page under development on localhost:8080 never reaches
        // Studio's origin on localhost:8081.
        tab.origin = Some("vy://localhost:8080".into());
        assert_eq!(
            tab.request_verdict("http://localhost:8081/_dev/agent"),
            refused
        );

        // A local file has no origin and no plain http.
        tab.origin = None;
        assert_eq!(tab.request_verdict("http://localhost:8081/"), refused);

        // A list that names nothing reaches nothing, not even the page's
        // own loopback origin (SPEC-5.2.8; the tab's gate is the same).
        tab.origin = Some("vy://localhost:8081".into());
        tab.net_origins.clear();
        assert_eq!(tab.request_verdict("http://localhost:8081/_dev/x"), refused);
        assert_eq!(tab.request_verdict("https://api.example/x"), refused);
    }
}
