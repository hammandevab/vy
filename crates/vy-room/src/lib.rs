//! Rooms for multiplayer pages (docs/multiplayer/README.md).
//!
//! A room is one game of a page's with its players. What happens in it is
//! decided by the page's room module: a WebAssembly module with no imports
//! at all, which this crate runs with a fuel budget and a memory cap. The
//! module cannot read a clock, draw a random number or reach anything
//! outside its own memory; the time comes with every call and the seed
//! with the first. The same calls therefore give the same answers on any
//! server, byte for byte.
//!
//! Nothing here runs by itself. There is no thread and no timer: a room
//! is computed when one of its players asks, and a room nobody asks about
//! costs nothing until it is swept away at somebody else's request.
//!
//! The crate knows nothing of HTTP. [`Rooms::join`], [`Rooms::sync`] and
//! [`Rooms::leave`] take the bodies a server received and give the bodies
//! it answers with, and the time and the randomness come from the caller.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use wasmtime::{
    Config, Engine, ExternType, Instance, Memory, Module, Store, StoreLimits, StoreLimitsBuilder,
    TypedFunc, ValType,
};

/// The version of the room contract a module must answer with from
/// `room_abi`.
pub const ROOM_ABI: i32 = 1;

/// Bytes of a ticket: what a player shows to speak for its place.
pub const TICKET: usize = 16;

/// The most characters of a room code.
pub const MAX_CODE: usize = 8;

/// In the length of a joining player's room code: the room, if this
/// opens it, may be counted ([`Rooms::count`]). A code is never so long
/// that its length has this bit.
pub const LISTED: u8 = 0x80;

/// The most rooms one count asks about ([`Rooms::count`]).
pub const MAX_COUNT: usize = 32;

/// The most rooms one list tells of ([`Rooms::list`]), and the most
/// bytes a module may say of a room in it ([`INFO`]).
pub const MAX_LIST: usize = 64;
pub const MAX_INFO: usize = 32;

/// An export a room module may have besides [`EXPORTS`]: what the room
/// is now, in the game's own bytes, for the page's list of rooms
/// ([`Rooms::list`]): `room_info(now) -> ptr << 32 | len`, at most
/// [`MAX_INFO`] bytes. A module without it is listed with nothing said.
pub const INFO: (&str, &[ValType], &[ValType]) = ("room_info", &[ValType::I64], &[ValType::I64]);

/// An export a room module may have besides [`EXPORTS`]: who a player is,
/// for a game that keeps something for its players or shows their names
/// ([`Rooms::who`]): `room_who(now, slot, ptr, len)`, with the account's
/// number ([`UID`] bytes) and its name. It comes from the server, which has
/// checked it, and never from the page. A module without it is not told.
pub const WHO: (&str, &[ValType], &[ValType]) = (
    "room_who",
    &[ValType::I64, ValType::I32, ValType::I32, ValType::I32],
    &[],
);

/// Bytes of an account's number, first in what [`WHO`] is given.
pub const UID: usize = 16;

/// The exports of a room module, with their WebAssembly types.
pub const EXPORTS: [(&str, &[ValType], &[ValType]); 6] = [
    ("room_abi", &[], &[ValType::I32]),
    ("room_alloc", &[ValType::I32], &[ValType::I32]),
    ("room_open", &[ValType::I64], &[]),
    (
        "room_join",
        &[ValType::I64, ValType::I32, ValType::I32],
        &[ValType::I32],
    ),
    ("room_leave", &[ValType::I64, ValType::I32], &[]),
    (
        "room_sync",
        &[ValType::I64, ValType::I32, ValType::I32, ValType::I32],
        &[ValType::I64],
    ),
];

/// What a server allows its rooms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Rooms open at once, over all pages.
    pub rooms: usize,
    /// Players in one room, whatever its module would take.
    pub players: usize,
    /// Bytes of a room module.
    pub module_bytes: usize,
    /// Bytes of a room's memory.
    pub memory_bytes: usize,
    /// Entries of a room's table: memory of the server's that the cap on
    /// the module's own memory does not count.
    pub table_entries: usize,
    /// Fuel for one call into a module: about one unit per instruction.
    pub fuel: u64,
    /// Bytes of what a player sends the module in one request.
    pub ask_bytes: usize,
    /// Bytes of what the module answers.
    pub view_bytes: usize,
    /// A player that has not asked for this long, in ms, has left.
    pub idle_ms: u64,
    /// A room older than this, in ms, is closed.
    pub age_ms: u64,
    /// Requests a player may make in a second, and at once after a pause.
    pub asks_per_second: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            rooms: 64,
            players: 16,
            module_bytes: 4 << 20,
            memory_bytes: 16 << 20,
            table_entries: 1 << 16,
            fuel: 100_000_000,
            ask_bytes: 512,
            view_bytes: 64 << 10,
            idle_ms: 10_000,
            age_ms: 6 * 60 * 60 * 1000,
            asks_per_second: 120,
        }
    }
}

/// Why a request was not served.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The page has no room module here.
    NoRooms,
    /// The page's rooms do not ask who a player is ([`WHO`]).
    NoNames,
    /// The body is not what the request should carry.
    Malformed,
    /// The ticket is for no player: it left, was away too long, or its
    /// room closed.
    Gone,
    /// The room, or the server's rooms, are full.
    Full,
    /// The player asks more often than it may.
    TooOften,
    /// The room's module failed; the room is closed.
    Broken(String),
}

impl Refusal {
    /// The HTTP status a server answers with.
    pub fn status(&self) -> u16 {
        match self {
            Refusal::NoRooms | Refusal::NoNames => 404,
            Refusal::Malformed => 400,
            Refusal::Gone => 410,
            Refusal::Full => 503,
            Refusal::TooOften => 429,
            Refusal::Broken(_) => 500,
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NoRooms => write!(f, "the page has no rooms"),
            Refusal::NoNames => write!(f, "the page's rooms do not ask who a player is"),
            Refusal::Malformed => write!(f, "malformed request"),
            Refusal::Gone => write!(f, "no such player"),
            Refusal::Full => write!(f, "full"),
            Refusal::TooOften => write!(f, "too many requests"),
            Refusal::Broken(why) => write!(f, "the room failed: {why}"),
        }
    }
}

/// Why a module is not a room module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotARoomModule(pub String);

impl fmt::Display for NotARoomModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a room module: {}", self.0)
    }
}

impl std::error::Error for NotARoomModule {}

fn engine() -> Result<Engine, NotARoomModule> {
    let mut config = Config::new();
    config.consume_fuel(true);
    // As a tab's engine (vy-runtime): nothing that may differ between
    // machines, so a room is the same room everywhere.
    config.wasm_relaxed_simd(false);
    config.cranelift_nan_canonicalization(true);
    // On the thread that asks. Wasmtime's own way is a pool of threads for
    // the whole process, which never ends, and a panic where it cannot be
    // started: a server would keep it for a module it compiles once.
    config.parallel_compilation(false);
    Engine::new(&config).map_err(|e| NotARoomModule(format!("no engine: {e}")))
}

/// Check that `module` is a room module by its shape: no imports, the six
/// functions with their types and the memory, perhaps [`INFO`] and
/// [`WHO`], and no other export.
fn check_shape(module: &Module) -> Result<(), NotARoomModule> {
    let bad = |why: String| Err(NotARoomModule(why));
    if let Some(import) = module.imports().next() {
        return bad(format!(
            "it imports {}.{}; a room module imports nothing",
            import.module(),
            import.name()
        ));
    }
    let mut memory = false;
    let mut found = [false; EXPORTS.len()];
    for export in module.exports() {
        match export.ty() {
            ExternType::Memory(_) if export.name() == "memory" => memory = true,
            ExternType::Func(ty) => {
                let same = |have: &mut dyn Iterator<Item = ValType>, want: &[ValType]| {
                    let have: Vec<ValType> = have.collect();
                    have.len() == want.len()
                        && have.iter().zip(want).all(|(a, b)| ValType::eq(a, b))
                };
                if let Some(may) = [INFO, WHO].iter().find(|e| e.0 == export.name()) {
                    if !same(&mut ty.params(), may.1) || !same(&mut ty.results(), may.2) {
                        return bad(format!("{} has the wrong type", export.name()));
                    }
                    continue;
                }
                let Some(i) = EXPORTS.iter().position(|e| e.0 == export.name()) else {
                    return bad(format!("it exports the function {}", export.name()));
                };
                if !same(&mut ty.params(), EXPORTS[i].1) || !same(&mut ty.results(), EXPORTS[i].2) {
                    return bad(format!("{} has the wrong type", export.name()));
                }
                found[i] = true;
            }
            _ => return bad(format!("it exports {}", export.name())),
        }
    }
    if !memory {
        return bad("it does not export its memory as `memory`".into());
    }
    if let Some(i) = found.iter().position(|f| !f) {
        return bad(format!("it does not export {}", EXPORTS[i].0));
    }
    Ok(())
}

/// One room's instance of a module.
struct Machine {
    store: Store<StoreLimits>,
    memory: Memory,
    alloc: TypedFunc<i32, i32>,
    join: TypedFunc<(i64, i32, i32), i32>,
    leave: TypedFunc<(i64, i32), ()>,
    sync: TypedFunc<(i64, i32, i32, i32), i64>,
    info: Option<TypedFunc<i64, i64>>,
    who: Option<TypedFunc<(i64, i32, i32, i32), ()>>,
    fuel: u64,
    /// The most fuel any call of any room has used.
    peak: Arc<AtomicU64>,
}

impl Machine {
    /// Instantiate `module` and open its room with `seed`.
    fn open(
        engine: &Engine,
        module: &Module,
        limits: &Limits,
        seed: u64,
        peak: &Arc<AtomicU64>,
    ) -> Result<Self, String> {
        let store_limits = StoreLimitsBuilder::new()
            .memory_size(limits.memory_bytes)
            .table_elements(limits.table_entries)
            .instances(1)
            .memories(1)
            .tables(1)
            .trap_on_grow_failure(true)
            .build();
        let mut store = Store::new(engine, store_limits);
        store.limiter(|limits| limits);
        let err = |e: wasmtime::Error| format!("{e:#}");
        // A start function, should the module have one, runs here, on the
        // same budget as a call.
        store.set_fuel(limits.fuel).map_err(err)?;
        let instance = Instance::new(&mut store, module, &[]).map_err(err)?;
        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or("no memory")?;
        let abi = instance
            .get_typed_func::<(), i32>(&mut store, "room_abi")
            .map_err(err)?;
        let open = instance
            .get_typed_func::<i64, ()>(&mut store, "room_open")
            .map_err(err)?;
        let mut machine = Machine {
            alloc: instance
                .get_typed_func(&mut store, "room_alloc")
                .map_err(err)?,
            join: instance
                .get_typed_func(&mut store, "room_join")
                .map_err(err)?,
            leave: instance
                .get_typed_func(&mut store, "room_leave")
                .map_err(err)?,
            sync: instance
                .get_typed_func(&mut store, "room_sync")
                .map_err(err)?,
            info: instance.get_typed_func(&mut store, INFO.0).ok(),
            who: instance.get_typed_func(&mut store, WHO.0).ok(),
            store,
            memory,
            fuel: limits.fuel,
            peak: Arc::clone(peak),
        };
        let version = abi.call(&mut machine.store, ()).map_err(err)?;
        if version != ROOM_ABI {
            return Err(format!(
                "room_abi answers {version}; this server runs {ROOM_ABI}"
            ));
        }
        machine.refuel()?;
        open.call(&mut machine.store, seed as i64).map_err(err)?;
        machine.spent();
        Ok(machine)
    }

    /// Note what the call just made cost.
    fn spent(&mut self) {
        let left = self.store.get_fuel().unwrap_or(0);
        self.peak
            .fetch_max(self.fuel.saturating_sub(left), Ordering::Relaxed);
    }

    fn refuel(&mut self) -> Result<(), String> {
        self.store.set_fuel(self.fuel).map_err(|e| format!("{e:#}"))
    }

    /// Write `bytes` where the module says a question of that length goes.
    /// The address and length to pass on; `None` when the module has no
    /// room for a question that long. That is the module's answer to
    /// whoever asked, not a fault of the room's.
    fn give(&mut self, bytes: &[u8]) -> Result<Option<(i32, i32)>, String> {
        if bytes.is_empty() {
            return Ok(Some((0, 0)));
        }
        let len = i32::try_from(bytes.len()).map_err(|_| "too long")?;
        self.refuel()?;
        let ptr = self
            .alloc
            .call(&mut self.store, len)
            .map_err(|e| format!("room_alloc: {e:#}"))?;
        if ptr == 0 {
            return Ok(None);
        }
        self.memory
            .write(&mut self.store, ptr as u32 as usize, bytes)
            .map_err(|_| format!("room_alloc points outside the memory ({ptr})"))?;
        Ok(Some((ptr, len)))
    }

    /// The place the module gives; `None` when what the player sent is
    /// longer than the module takes.
    fn join(&mut self, now: i64, payload: &[u8]) -> Result<Option<i32>, String> {
        let Some((ptr, len)) = self.give(payload)? else {
            return Ok(None);
        };
        self.refuel()?;
        let slot = self
            .join
            .call(&mut self.store, (now, ptr, len))
            .map_err(|e| format!("room_join: {e:#}"))?;
        self.spent();
        Ok(Some(slot))
    }

    fn leave(&mut self, now: i64, slot: i32) -> Result<(), String> {
        self.refuel()?;
        self.leave
            .call(&mut self.store, (now, slot))
            .map_err(|e| format!("room_leave: {e:#}"))?;
        self.spent();
        Ok(())
    }

    /// The module's answer; `None` when what the player sent is longer
    /// than the module takes.
    fn sync(
        &mut self,
        now: i64,
        slot: i32,
        payload: &[u8],
        most: usize,
    ) -> Result<Option<Vec<u8>>, String> {
        let Some((ptr, len)) = self.give(payload)? else {
            return Ok(None);
        };
        self.refuel()?;
        let at = self
            .sync
            .call(&mut self.store, (now, slot, ptr, len))
            .map_err(|e| format!("room_sync: {e:#}"))?;
        self.spent();
        let (ptr, len) = ((at >> 32) as u32 as usize, at as u32 as usize);
        if len > most {
            return Err(format!("room_sync answers {len} bytes; at most {most}"));
        }
        let mut view = vec![0; len];
        self.memory
            .read(&self.store, ptr, &mut view)
            .map_err(|_| format!("room_sync points outside the memory ({ptr}, {len})"))?;
        Ok(Some(view))
    }
}

impl Machine {
    /// What the module says the room is now, for the list of rooms:
    /// nothing from a module without [`INFO`].
    fn info(&mut self, now: i64) -> Result<Vec<u8>, String> {
        let Some(info) = self.info.clone() else {
            return Ok(Vec::new());
        };
        self.refuel()?;
        let at = info
            .call(&mut self.store, now)
            .map_err(|e| format!("room_info: {e:#}"))?;
        self.spent();
        let (ptr, len) = ((at >> 32) as u32 as usize, at as u32 as usize);
        if len > MAX_INFO {
            return Err(format!("room_info answers {len} bytes; at most {MAX_INFO}"));
        }
        let mut said = vec![0; len];
        self.memory
            .read(&self.store, ptr, &mut said)
            .map_err(|_| format!("room_info points outside the memory ({ptr}, {len})"))?;
        Ok(said)
    }
}

impl Machine {
    /// Tell the module who the player at `slot` is. `false` when it has no
    /// place for a name that long, which is as if it was never told.
    fn who(&mut self, now: i64, slot: i32, who: &[u8]) -> Result<bool, String> {
        let Some(call) = self.who.clone() else {
            return Ok(false);
        };
        let Some((ptr, len)) = self.give(who)? else {
            return Ok(false);
        };
        self.refuel()?;
        call.call(&mut self.store, (now, slot, ptr, len))
            .map_err(|e| format!("room_who: {e:#}"))?;
        self.spent();
        Ok(true)
    }
}

struct Player {
    ticket: [u8; TICKET],
    slot: i32,
    seen: u64,
    /// The account the server has said it is ([`Rooms::who`]).
    who: Option<[u8; UID]>,
    /// What it may still ask, in thousandths of a request.
    allowance: u64,
    refilled: u64,
}

struct Room {
    id: u64,
    page: String,
    code: String,
    /// The first open room may be given to whoever asks for any.
    public: bool,
    /// Its first player asked for it to be counted ([`LISTED`]): a room
    /// a page opens for anyone. Only such a room is told of by
    /// [`Rooms::count`].
    listed: bool,
    opened: u64,
    machine: Machine,
    players: Vec<Player>,
}

impl Room {
    fn clock(&self, now: u64) -> i64 {
        now.saturating_sub(self.opened) as i64
    }
}

/// How many of what a server's rooms hold, for its log and its tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Census {
    /// Open rooms.
    pub rooms: usize,
    /// Players in them.
    pub players: usize,
    /// Rooms closed because their module failed, ever.
    pub broken: u64,
    /// The most fuel one call into a module has used, ever: how near the
    /// dearest call came to [`Limits::fuel`].
    pub peak_fuel: u64,
}

/// The source of a server's tickets, seeds and room codes: it fills the
/// slice with bytes nobody can guess.
pub type Random = Box<dyn FnMut(&mut [u8]) + Send>;

/// A server's rooms.
pub struct Rooms {
    engine: Engine,
    limits: Limits,
    random: Random,
    modules: HashMap<String, Module>,
    rooms: Vec<Room>,
    /// Ticket to room id.
    tickets: HashMap<[u8; TICKET], u64>,
    next_id: u64,
    swept: u64,
    broken: u64,
    /// Why rooms have failed since [`Rooms::take_failures`] was last
    /// called: the page and the reason, for the operator's log.
    failures: Vec<(String, String)>,
    peak: Arc<AtomicU64>,
}

/// A room code as a server keeps it: capital letters and digits.
fn code_of(bytes: &[u8]) -> Option<String> {
    if bytes.len() > MAX_CODE {
        return None;
    }
    bytes
        .iter()
        .map(|b| match b.to_ascii_uppercase() {
            c @ (b'A'..=b'Z' | b'0'..=b'9') => Some(c as char),
            _ => None,
        })
        .collect()
}

impl Rooms {
    /// No rooms yet, and no page that can have any.
    pub fn new(limits: Limits, random: Random) -> Result<Rooms, NotARoomModule> {
        Ok(Rooms {
            engine: engine()?,
            limits,
            random,
            modules: HashMap::new(),
            rooms: Vec::new(),
            tickets: HashMap::new(),
            next_id: 1,
            swept: 0,
            broken: 0,
            failures: Vec::new(),
            peak: Arc::default(),
        })
    }

    /// Let `page` have rooms run by the room module `wasm`. The module is
    /// checked by its shape and by opening a room with it once.
    pub fn add_module(&mut self, page: &str, wasm: &[u8]) -> Result<(), NotARoomModule> {
        if wasm.len() > self.limits.module_bytes {
            return Err(NotARoomModule(format!(
                "{} bytes; at most {}",
                wasm.len(),
                self.limits.module_bytes
            )));
        }
        let module =
            Module::new(&self.engine, wasm).map_err(|e| NotARoomModule(format!("{e:#}")))?;
        check_shape(&module)?;
        // A room of its own, opened and dropped; what it cost is not a room's.
        Machine::open(&self.engine, &module, &self.limits, 0, &Arc::default())
            .map_err(NotARoomModule)?;
        self.modules.insert(page.to_string(), module);
        Ok(())
    }

    /// Whether `page` has a room module.
    pub fn has(&self, page: &str) -> bool {
        self.modules.contains_key(page)
    }

    /// The pages that have a room module, in order.
    pub fn pages(&self) -> Vec<String> {
        let mut pages: Vec<String> = self.modules.keys().cloned().collect();
        pages.sort();
        pages
    }

    /// The limits these rooms are held to.
    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// What is open now.
    pub fn census(&self) -> Census {
        Census {
            rooms: self.rooms.len(),
            players: self.rooms.iter().map(|r| r.players.len()).sum(),
            broken: self.broken,
            peak_fuel: self.peak.load(Ordering::Relaxed),
        }
    }

    fn close_broken(&mut self, index: usize, why: &str) {
        let room = self.rooms.swap_remove(index);
        for p in &room.players {
            self.tickets.remove(&p.ticket);
        }
        self.broken += 1;
        // Kept for whoever runs the server, wherever the room failed: a
        // failure in a sweep or on the way to another room is nobody's
        // answer. No more than a log can use is kept.
        if self.failures.len() < 64 {
            self.failures.push((room.page, why.to_string()));
        }
    }

    /// Why rooms have failed since this was last called, oldest first:
    /// the page and the reason. For the operator's log; a player is told
    /// only that its room failed.
    pub fn take_failures(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.failures)
    }

    /// Let go of the players who have been away too long and the rooms
    /// that are empty or too old. Called by every request, and does its
    /// work at most four times a second.
    ///
    /// A room where nobody has asked for the idle time, or that has had
    /// its time, is let go without a call into its module: there is
    /// nobody to tell, and the call would have to catch up all the time
    /// nobody asked. A player is said to have left only in a room where
    /// someone else still asks, and that room is at most the idle time
    /// behind.
    pub fn sweep(&mut self, now: u64) {
        if now < self.swept + 250 && now >= self.swept {
            return;
        }
        self.swept = now;
        let limits = self.limits;
        let idle = |p: &Player| now.saturating_sub(p.seen) > limits.idle_ms;
        let mut i = 0;
        while i < self.rooms.len() {
            let room = &mut self.rooms[i];
            let old = now.saturating_sub(room.opened) > limits.age_ms;
            if old || room.players.iter().all(idle) {
                let room = self.rooms.swap_remove(i);
                for p in &room.players {
                    self.tickets.remove(&p.ticket);
                }
                continue;
            }
            let clock = room.clock(now);
            let mut failed = None;
            let mut k = 0;
            while k < room.players.len() {
                if !idle(&room.players[k]) {
                    k += 1;
                    continue;
                }
                let gone = room.players.swap_remove(k);
                self.tickets.remove(&gone.ticket);
                if let Err(why) = room.machine.leave(clock, gone.slot) {
                    failed = Some(why);
                    break;
                }
            }
            match failed {
                Some(why) => self.close_broken(i, &why),
                None => i += 1,
            }
        }
    }

    fn new_code(&mut self, page: &str) -> String {
        // Letters that are not mistaken for each other or for digits.
        const LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
        loop {
            let mut bytes = [0u8; 4];
            (self.random)(&mut bytes);
            let code: String = bytes
                .iter()
                .map(|b| LETTERS[*b as usize % LETTERS.len()] as char)
                .collect();
            if !self.rooms.iter().any(|r| r.page == page && r.code == code) {
                return code;
            }
        }
    }

    fn open_room(
        &mut self,
        now: u64,
        page: &str,
        code: String,
        public: bool,
        listed: bool,
    ) -> Result<usize, Refusal> {
        if self.rooms.len() >= self.limits.rooms {
            return Err(Refusal::Full);
        }
        let module = self.modules.get(page).ok_or(Refusal::NoRooms)?;
        let mut seed = [0u8; 8];
        (self.random)(&mut seed);
        let machine = Machine::open(
            &self.engine,
            module,
            &self.limits,
            u64::from_le_bytes(seed),
            &self.peak,
        )
        .map_err(Refusal::Broken)?;
        self.rooms.push(Room {
            id: self.next_id,
            page: page.to_string(),
            code,
            public,
            listed,
            opened: now,
            machine,
            players: Vec::new(),
        });
        self.next_id += 1;
        Ok(self.rooms.len() - 1)
    }

    /// Seat a player in the room at `index`. `None`: the room is full.
    fn seat(&mut self, now: u64, index: usize, payload: &[u8]) -> Result<Option<Vec<u8>>, Refusal> {
        let limits = self.limits;
        let room = &mut self.rooms[index];
        if room.players.len() >= limits.players {
            return Ok(None);
        }
        let clock = room.clock(now);
        let slot = match room.machine.join(clock, payload) {
            Ok(Some(slot)) => slot,
            // Longer than the module takes: a no to whoever asked.
            Ok(None) => return Err(Refusal::Malformed),
            Err(why) => {
                self.close_broken(index, &why);
                return Err(Refusal::Broken(why));
            }
        };
        if slot < 0 {
            return Ok(None);
        }
        if slot > 255 || room.players.iter().any(|p| p.slot == slot) {
            let why = format!("room_join gave the place {slot}");
            self.close_broken(index, &why);
            return Err(Refusal::Broken(why));
        }
        let mut ticket = [0u8; TICKET];
        loop {
            (self.random)(&mut ticket);
            if !self.tickets.contains_key(&ticket) {
                break;
            }
        }
        let room = &mut self.rooms[index];
        room.players.push(Player {
            ticket,
            slot,
            seen: now,
            who: None,
            allowance: u64::from(limits.asks_per_second) * 1000,
            refilled: now,
        });
        self.tickets.insert(ticket, room.id);
        let mut answer = ticket.to_vec();
        answer.push(slot as u8);
        answer.push(room.code.len() as u8);
        answer.extend_from_slice(room.code.as_bytes());
        Ok(Some(answer))
    }

    /// A player wants in. `body` is the length of a room code, the code
    /// (none: any open room, or a new one) and what the page's module is
    /// to know of the player. The length may have [`LISTED`] in it: a room
    /// that this opens is one a page opens for anyone, and may be counted.
    /// The answer is the player's ticket, its place and the room's code.
    pub fn join(&mut self, now: u64, page: &str, body: &[u8]) -> Result<Vec<u8>, Refusal> {
        if !self.has(page) {
            return Err(Refusal::NoRooms);
        }
        self.sweep(now);
        let (&first, rest) = body.split_first().ok_or(Refusal::Malformed)?;
        let (n, listed) = (first & !LISTED, first & LISTED != 0);
        if rest.len() < n as usize {
            return Err(Refusal::Malformed);
        }
        let (code, payload) = rest.split_at(n as usize);
        let code = code_of(code).ok_or(Refusal::Malformed)?;
        if payload.len() > self.limits.ask_bytes {
            return Err(Refusal::Malformed);
        }
        if code.is_empty() {
            // The fullest open room that has a place.
            let mut order: Vec<(usize, u64)> = self
                .rooms
                .iter()
                .filter(|r| r.public && r.page == page)
                .map(|r| (r.players.len(), r.id))
                .collect();
            order.sort_by(|a, b| b.cmp(a));
            for (_, id) in order {
                let Some(index) = self.rooms.iter().position(|r| r.id == id) else {
                    continue;
                };
                match self.seat(now, index, payload) {
                    Ok(Some(answer)) => return Ok(answer),
                    // Full, or it failed and is closed: the next one.
                    Ok(None) | Err(Refusal::Broken(_)) => continue,
                    Err(other) => return Err(other),
                }
            }
            let code = self.new_code(page);
            let index = self.open_room(now, page, code, true, false)?;
            return self.seat_in_new(now, index, payload);
        }
        match self
            .rooms
            .iter()
            .position(|r| r.page == page && r.code == code)
        {
            Some(index) => self.seat(now, index, payload)?.ok_or(Refusal::Full),
            None => {
                let index = self.open_room(now, page, code, false, listed)?;
                self.seat_in_new(now, index, payload)
            }
        }
    }

    /// Seat a player in the room just opened at `index`. A room opened
    /// for a player it did not take is not kept.
    fn seat_in_new(&mut self, now: u64, index: usize, payload: &[u8]) -> Result<Vec<u8>, Refusal> {
        let id = self.rooms[index].id;
        let seated = self.seat(now, index, payload);
        if !matches!(seated, Ok(Some(_))) {
            if let Some(i) = self.rooms.iter().position(|r| r.id == id) {
                self.rooms.swap_remove(i);
            }
        }
        seated?.ok_or(Refusal::Full)
    }

    /// The room and the player a ticket is for.
    fn holder(&self, page: &str, ticket: &[u8]) -> Result<(usize, usize), Refusal> {
        let ticket: [u8; TICKET] = ticket.try_into().map_err(|_| Refusal::Malformed)?;
        let id = self.tickets.get(&ticket).ok_or(Refusal::Gone)?;
        let index = self
            .rooms
            .iter()
            .position(|r| r.id == *id && r.page == page)
            .ok_or(Refusal::Gone)?;
        let player = self.rooms[index]
            .players
            .iter()
            .position(|p| p.ticket == ticket)
            .ok_or(Refusal::Gone)?;
        Ok((index, player))
    }

    /// A player asks. `body` is its ticket and what its page says to the
    /// module; the answer is what the module says back.
    pub fn sync(&mut self, now: u64, page: &str, body: &[u8]) -> Result<Vec<u8>, Refusal> {
        if !self.has(page) {
            return Err(Refusal::NoRooms);
        }
        self.sweep(now);
        if body.len() < TICKET || body.len() - TICKET > self.limits.ask_bytes {
            return Err(Refusal::Malformed);
        }
        let (ticket, payload) = body.split_at(TICKET);
        let (index, player) = self.holder(page, ticket)?;
        let limits = self.limits;
        let room = &mut self.rooms[index];
        let clock = room.clock(now);
        let p = &mut room.players[player];
        // A second's worth at most is saved up.
        let full = u64::from(limits.asks_per_second) * 1000;
        let earned = now.saturating_sub(p.refilled) * u64::from(limits.asks_per_second);
        p.allowance = (p.allowance + earned).min(full);
        p.refilled = now;
        if p.allowance < 1000 {
            return Err(Refusal::TooOften);
        }
        p.allowance -= 1000;
        let slot = p.slot;
        match room.machine.sync(clock, slot, payload, limits.view_bytes) {
            Ok(Some(view)) => {
                // A sign of life is a question the module took, with the
                // clock: one it had no room for moved nothing, and a
                // player that sends only such has gone quiet.
                room.players[player].seen = now;
                Ok(view)
            }
            // Longer than the module takes: a no to whoever asked.
            Ok(None) => Err(Refusal::Malformed),
            Err(why) => {
                self.close_broken(index, &why);
                Err(Refusal::Broken(why))
            }
        }
    }

    /// Whether the player `ticket` is for may be named: it is here, its
    /// module asks who a player is, and nobody has said so already. For a
    /// server to ask before it does the work of finding out.
    pub fn may_name(&mut self, now: u64, page: &str, ticket: &[u8]) -> Result<(), Refusal> {
        if !self.has(page) {
            return Err(Refusal::NoRooms);
        }
        self.sweep(now);
        let (index, player) = self.holder(page, ticket)?;
        let room = &self.rooms[index];
        if room.machine.who.is_none() {
            return Err(Refusal::NoNames);
        }
        // One place is one person's for as long as it is held.
        match room.players[player].who {
            Some(_) => Err(Refusal::Malformed),
            None => Ok(()),
        }
    }

    /// The player `ticket` is for is the account `uid`, called `name`: the
    /// **server** has checked it, and says so to the room's module
    /// ([`WHO`]). Once for each place. That the same account is in the room
    /// from somewhere else already is the module's to see and to decide on.
    pub fn who(
        &mut self,
        now: u64,
        page: &str,
        ticket: &[u8],
        uid: &[u8; UID],
        name: &str,
    ) -> Result<(), Refusal> {
        self.may_name(now, page, ticket)?;
        let (index, player) = self.holder(page, ticket)?;
        let room = &mut self.rooms[index];
        let clock = room.clock(now);
        let slot = room.players[player].slot;
        let told = [&uid[..], name.as_bytes()].concat();
        match room.machine.who(clock, slot, &told) {
            Ok(true) => {
                room.players[player].who = Some(*uid);
                Ok(())
            }
            Ok(false) => Err(Refusal::Malformed),
            Err(why) => {
                self.close_broken(index, &why);
                Err(Refusal::Broken(why))
            }
        }
    }

    /// How many players are in each of the rooms of `page` that `body`
    /// names: the number of codes, then each code's length and the code.
    /// The answer is a byte a code, 0 for a code no room has. Only a room
    /// its first player asked to be counted ([`LISTED`]), or one given to
    /// whoever asks for any, is told of: a room of one's own behind a code
    /// stays unseen to whoever names every code (granskning 0064, fynd 1). A page names the rooms it
    /// opens for anyone, to show where people play. At most
    /// [`MAX_COUNT`] codes.
    pub fn count(&mut self, now: u64, page: &str, body: &[u8]) -> Result<Vec<u8>, Refusal> {
        if !self.has(page) {
            return Err(Refusal::NoRooms);
        }
        self.sweep(now);
        let (&n, mut rest) = body.split_first().ok_or(Refusal::Malformed)?;
        if usize::from(n) > MAX_COUNT {
            return Err(Refusal::Malformed);
        }
        let mut answer = Vec::with_capacity(usize::from(n));
        for _ in 0..n {
            let (&len, after) = rest.split_first().ok_or(Refusal::Malformed)?;
            if after.len() < usize::from(len) {
                return Err(Refusal::Malformed);
            }
            let (code, after) = after.split_at(usize::from(len));
            let code = code_of(code)
                .filter(|c| !c.is_empty())
                .ok_or(Refusal::Malformed)?;
            let players = self
                .rooms
                .iter()
                .find(|r| r.page == page && r.code == code && (r.listed || r.public))
                .map_or(0, |r| r.players.len());
            answer.push(players.min(255) as u8);
            rest = after;
        }
        if !rest.is_empty() {
            return Err(Refusal::Malformed);
        }
        Ok(answer)
    }

    /// The rooms of `page` that [`Rooms::count`] tells of, at most
    /// [`MAX_LIST`]: how many there are, then for each its code's length
    /// and code, how many players it has, and what its module says of it
    /// ([`INFO`]): that many bytes after their number. The body is empty.
    /// A room whose module fails to say is closed, as on any call.
    pub fn list(&mut self, now: u64, page: &str, body: &[u8]) -> Result<Vec<u8>, Refusal> {
        if !self.has(page) {
            return Err(Refusal::NoRooms);
        }
        if !body.is_empty() {
            return Err(Refusal::Malformed);
        }
        self.sweep(now);
        let shown: Vec<usize> = (0..self.rooms.len())
            .filter(|&k| {
                let r = &self.rooms[k];
                r.page == page && (r.listed || r.public)
            })
            .take(MAX_LIST)
            .collect();
        let mut answer = vec![0u8];
        let mut broken = Vec::new();
        for k in shown {
            let room = &mut self.rooms[k];
            let clock = room.clock(now);
            let said = match room.machine.info(clock) {
                Ok(said) => said,
                Err(why) => {
                    broken.push((room.id, why));
                    continue;
                }
            };
            answer[0] += 1;
            answer.push(room.code.len() as u8);
            answer.extend_from_slice(room.code.as_bytes());
            answer.push(room.players.len().min(255) as u8);
            answer.push(said.len() as u8);
            answer.extend_from_slice(&said);
        }
        for (id, why) in broken {
            if let Some(index) = self.rooms.iter().position(|r| r.id == id) {
                self.close_broken(index, &why);
            }
        }
        Ok(answer)
    }

    /// A player leaves. `body` is its ticket.
    pub fn leave(&mut self, now: u64, page: &str, body: &[u8]) -> Result<(), Refusal> {
        if !self.has(page) {
            return Err(Refusal::NoRooms);
        }
        self.sweep(now);
        let (index, player) = self.holder(page, body)?;
        let room = &mut self.rooms[index];
        let clock = room.clock(now);
        let gone = room.players.swap_remove(player);
        self.tickets.remove(&gone.ticket);
        if let Err(why) = room.machine.leave(clock, gone.slot) {
            self.close_broken(index, &why);
            return Err(Refusal::Broken(why));
        }
        if self.rooms[index].players.is_empty() {
            self.rooms.swap_remove(index);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
