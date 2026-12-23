//! The tab process (SPEC-9.1.1): one `Runtime` driven by messages from
//! the main process, answering with display lists and everything else the
//! page produces. It holds no window, no rasterizer and no network
//! (SPEC-9.1.2): pixels are the main process's, and a page's own
//! requests go back to it as [`ToShell::FetchRequest`].
//!
//! The loop is one message at a time, in order, and every call into the
//! module happens here. Nothing in it reads a clock or the operating
//! system's entropy: the clock comes with each message and the random
//! key with the load, so the inbound stream is the whole session. The
//! main process records that stream from the frames it sends and replays
//! it by sending them again, which reproduces the session exactly
//! (SPEC-11.4.1, SPEC-2.1.5); the tab process itself never opens a file
//! (SPEC-9.1.3, `crate::process::spawn_process`).

use crate::ipc::{IpcTransport, LoadRequest, StyleSpec, ToShell, ToTab};
use std::collections::BTreeMap;
use std::io;
use vy_abi::event;
use vy_runtime::{
    Capabilities, ClockSource, CompileCache, CompileSource, LogSource, Options, Resource, Runtime,
    Transport,
};

/// How long a page rests after a forced suspend before it runs again
/// (SPEC-11.3.10), in ms of the shell's clock.
pub const REST_MS: i64 = 250;

/// The tab loop's state around the runtime.
pub struct TabLoop<T: IpcTransport> {
    transport: T,
    rt: Option<Runtime>,
    /// Set once the page is dead (trap or exit).
    stopped: bool,
    /// After a forced suspend (SPEC-5.3.3) the page rests until this
    /// clock and then runs again (SPEC-11.3.10); what comes for it
    /// meanwhile is held, in order, and given to it then.
    resting: Option<i64>,
    held: Vec<ToTab>,
    /// The latest clock the shell gave, in ms.
    clock_ms: i64,
    styles_sent: usize,
    images_sent: Vec<bool>,
    /// The models the shell holds: those sent and not let go since.
    models_sent: std::collections::BTreeSet<u32>,
    logs_sent: usize,
    last_links: Vec<vy_runtime::Link>,
    last_sem: Vec<vy_runtime::SemNode>,
    last_ime: Option<(f32, f32, f32, f32)>,
    last_focus: Option<i32>,
    /// The page's storage revision (`Runtime::storage_revision`) when the
    /// storage was last sent to the shell; 0 for a page that has sent
    /// none, which is the storage the shell started it with (SPEC-9.5.4).
    storage_sent: u64,
    /// Set by [`ToTab::CopyGesture`] and spent by the next event: that
    /// event is delivered as a copy gesture (SPEC-8.2.4).
    copy_gesture_armed: bool,
    /// The process's sandbox, sent as [`ToShell::Sandbox`] just before the
    /// first load is handled (SPEC-9.1.3).
    sandbox_report: Option<crate::sandbox::Report>,
    /// Set by [`ToTab::CodeCache`] and spent by the next message: when
    /// that is a load, the main process holds the compilation cache for
    /// it and offered this code, if any (SPEC-13.1.4).
    code_cache: Option<Option<Vec<u8>>>,
}

/// Capability ids packed as bits for [`LoadRequest::capabilities`].
pub fn pack_capabilities(caps: Capabilities) -> u8 {
    (1..=vy_abi::cap::MAX)
        .filter(|id| caps.has(*id))
        .fold(0u8, |bits, id| bits | 1 << (id - 1))
}

/// The capabilities behind packed bits; bits outside 1.0's ids are ignored.
pub fn unpack_capabilities(bits: u8) -> Capabilities {
    let mut caps = Capabilities::default();
    for id in 1..=vy_abi::cap::MAX {
        if bits & (1 << (id - 1)) != 0 {
            caps.set(id, true);
        }
    }
    caps
}

impl<T: IpcTransport> TabLoop<T> {
    /// A loop over `transport`.
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            rt: None,
            stopped: false,
            resting: None,
            held: Vec::new(),
            clock_ms: 0,
            styles_sent: 0,
            images_sent: Vec::new(),
            models_sent: std::collections::BTreeSet::new(),
            logs_sent: 0,
            last_links: Vec::new(),
            last_sem: Vec::new(),
            last_ime: None,
            last_focus: None,
            storage_sent: 0,
            copy_gesture_armed: false,
            sandbox_report: None,
            code_cache: None,
        }
    }

    /// Report `report` to the shell just before the first [`ToTab::Load`]
    /// is handled: the first thing the process says once it is asked to
    /// run page code, and said before any has run (SPEC-9.1.3).
    pub fn with_sandbox_report(mut self, report: crate::sandbox::Report) -> Self {
        self.sandbox_report = Some(report);
        self
    }

    /// Serve messages until the other side is gone or says
    /// [`ToTab::Shutdown`].
    pub fn run(&mut self) -> io::Result<()> {
        while let Some(body) = self.transport.recv()? {
            let msg = match ToTab::decode(&body) {
                Ok(m) => m,
                Err(e) => {
                    self.send(&ToShell::Stopped {
                        reason: format!("bad message from the shell: {e}"),
                    })?;
                    return Err(io::Error::new(io::ErrorKind::InvalidData, e.to_string()));
                }
            };
            if !self.handle(msg)? {
                break;
            }
        }
        Ok(())
    }

    fn send(&mut self, msg: &ToShell) -> io::Result<()> {
        self.transport.send(&msg.encode())
    }

    /// Handle one message; false when the loop should end.
    fn handle(&mut self, msg: ToTab) -> io::Result<bool> {
        // A resting page (SPEC-11.3.10): ticks are answered `Again` until
        // the rest is over, and what comes for it is held. What is not the
        // page's, a load and the end are taken at once; hiding ends it.
        if self.resting.is_some() && matches!(msg, ToTab::Visibility { visible: false, .. }) {
            self.wake()?;
            if self.resting.is_some() {
                // What came meanwhile sent it to rest again: it hears of
                // the hiding when it runs again, and its store goes now.
                self.held.push(msg);
                self.send_storage()?;
                return Ok(true);
            }
        }
        if let Some(until) = self.resting {
            match &msg {
                ToTab::Tick { clock_ms } if *clock_ms < until => {
                    self.clock_ms = *clock_ms;
                    self.send(&ToShell::Again)?;
                    return Ok(true);
                }
                ToTab::Tick { .. } => {
                    self.wake()?;
                    // (What came meanwhile may have sent it to rest again.)
                    if self.resting.is_some() {
                        self.send(&ToShell::Again)?;
                        return Ok(true);
                    }
                }
                ToTab::Load(_) => {
                    self.resting = None;
                    self.held.clear();
                }
                ToTab::Shutdown
                | ToTab::SaveStorage
                | ToTab::Clipboard { .. }
                | ToTab::StopRecording
                | ToTab::Raster { .. }
                | ToTab::CodeCache { .. } => {}
                _ => {
                    self.held.push(msg);
                    return Ok(true);
                }
            }
        }
        // Spent by this message, whatever it is: the cache was for the
        // load that follows its frame and for nothing later.
        let code_cache = self.code_cache.take();
        match msg {
            ToTab::CodeCache { code } => self.code_cache = Some(code),
            ToTab::Load(req) => self.load(*req, code_cache)?,
            ToTab::Tick { clock_ms } => self.tick(clock_ms)?,
            ToTab::Event {
                kind,
                a,
                b,
                c,
                d,
                clock_ms,
            } => {
                // Spent whether or not the page is alive: the grant was
                // for this event only.
                let gesture = std::mem::take(&mut self.copy_gesture_armed);
                if let Some(rt) = self.alive() {
                    rt.set_clock_ms(clock_ms);
                    let r = if gesture {
                        rt.event_as_copy_gesture(kind, a, b, c, d)
                    } else {
                        rt.event(kind, a, b, c, d)
                    };
                    self.settle(r.map(|_| ()))?;
                }
            }
            ToTab::CopyGesture => self.copy_gesture_armed = true,
            // The end of a recording the main process wrote; a replay
            // reads it and does nothing.
            ToTab::StopRecording => {}
            ToTab::TextInput { text, clock_ms } => {
                if let Some(rt) = self.alive() {
                    rt.set_clock_ms(clock_ms);
                    let r = rt.text_input(&text);
                    self.settle(r.map(|_| ()))?;
                }
            }
            ToTab::Resize {
                width,
                height,
                scale,
            } => {
                if let Some(rt) = self.alive() {
                    let r = rt.resize(width, height, scale);
                    self.settle(r)?;
                }
            }
            ToTab::Visibility { visible, clock_ms } => {
                if let Some(rt) = self.alive() {
                    rt.set_clock_ms(clock_ms);
                    let r = if visible {
                        rt.event(event::VISIBILITY, 1, 0, 0, 0).map(|_| ())
                    } else {
                        // Hidden: the page may write its state away first (SPEC-5.1.5).
                        rt.suspend()
                            .and_then(|_| rt.event(event::VISIBILITY, 0, 0, 0, 0))
                            .map(|_| ())
                    };
                    self.settle(r)?;
                    if !visible {
                        self.send_storage()?;
                    }
                }
            }
            ToTab::Grant { cap, granted } => {
                if let Some(rt) = self.alive() {
                    let r = rt.set_capability(cap, granted);
                    self.settle(r.map(|_| ()))?;
                }
            }
            ToTab::Identity { grant, tell } => {
                if let Some(rt) = self.alive() {
                    let grant = crate::ipc::id_grant(grant);
                    if tell {
                        let r = rt.set_identity(grant);
                        self.settle(r.map(|_| ()))?;
                    } else {
                        rt.set_id_grant(grant);
                    }
                }
            }
            ToTab::IdSigned {
                id,
                code,
                assertion,
            } => {
                if let Some(rt) = self.alive() {
                    // An answer that says yes and carries nothing is the
                    // runtime's to turn into a no (SPEC-G.2.3).
                    let answer = if code == vy_abi::err::OK {
                        Ok(&assertion[..])
                    } else {
                        Err(code)
                    };
                    let r = rt.id_signed(id, answer);
                    self.settle(r.map(|_| ()))?;
                }
            }
            ToTab::Messaging { grant, tell } => {
                if let Some(rt) = self.alive() {
                    let grant = crate::ipc::id_grant(grant);
                    if tell {
                        let r = rt.set_messaging(grant);
                        self.settle(r.map(|_| ()))?;
                    } else {
                        rt.set_msg_grant(grant);
                    }
                }
            }
            ToTab::MsgDone {
                kind,
                id,
                code,
                bytes,
            } => {
                if let Some(rt) = self.alive() {
                    let answer = if code == vy_abi::err::OK {
                        Ok(&bytes[..])
                    } else {
                        Err(code)
                    };
                    let r = match kind {
                        crate::ipc::SEALED_SENT => rt.msg_sent(id, answer),
                        crate::ipc::SEALED_SHOW => rt.msg_show(id, code),
                        _ => rt.msg_done(id, answer),
                    };
                    self.settle(r.map(|_| ()))?;
                }
            }
            ToTab::FetchResponse { id, status, body } => {
                if let Some(rt) = self.alive() {
                    let r = rt.fetch_complete(id, status, body);
                    self.settle(r.map(|_| ()))?;
                }
            }
            ToTab::Suspend => {
                if let Some(rt) = self.alive() {
                    let r = rt.suspend();
                    self.settle(r.map(|_| ()))?;
                }
                self.send_storage()?;
            }
            ToTab::Shutdown => {
                if let Some(rt) = self.alive() {
                    let r = rt.suspend();
                    self.settle(r.map(|_| ()))?;
                }
                self.send_storage()?;
                return Ok(false);
            }
            ToTab::SaveStorage => {
                // Only what the shell does not have: a page that changed
                // nothing since its storage was last sent says so, in a
                // frame without the storage. Every ask has its answer:
                // the shell asks again only once it has it.
                let changed = self
                    .rt
                    .as_ref()
                    .is_some_and(|rt| rt.storage_revision() != self.storage_sent);
                if changed {
                    let entries = self.storage_entries();
                    self.send(&ToShell::StorageSnapshot(entries))?;
                } else {
                    self.send(&ToShell::StorageUnchanged)?;
                }
            }
            ToTab::Clipboard { bytes } => {
                if let Some(rt) = &mut self.rt {
                    rt.set_clipboard(Some(bytes));
                }
            }
            ToTab::Raster {
                truncated,
                ops_done,
                units,
                budget,
            } => {
                if let Some(rt) = self.alive() {
                    let r = rt.raster_report(&vy_runtime::RasterReport {
                        truncated,
                        ops_done: ops_done as usize,
                        units,
                        budget,
                    });
                    self.settle(r)?;
                }
            }
        }
        Ok(true)
    }

    /// The runtime, when the page is alive.
    fn alive(&mut self) -> Option<&mut Runtime> {
        if self.stopped {
            None
        } else {
            self.rt.as_mut()
        }
    }

    /// Load a page. With `code_cache` the main process holds the
    /// compilation cache for this load: the module is taken from the code
    /// it offered instead of being compiled, or compiled and its code
    /// handed back, and [`ToShell::Code`] says which before `vy_init`
    /// runs, so before any code of the page has (SPEC-9.4.2). Without it
    /// the load compiles and nothing is said, as headless and under a
    /// recording.
    fn load(&mut self, req: LoadRequest, code_cache: Option<Option<Vec<u8>>>) -> io::Result<()> {
        if let Some(report) = self.sandbox_report.take() {
            self.send(&ToShell::Sandbox(report))?;
        }
        self.rt = None;
        self.stopped = false;
        self.styles_sent = 0;
        self.images_sent = vec![false; req.resources.len() + 1];
        self.models_sent.clear();
        self.logs_sent = 0;
        self.last_links.clear();
        self.last_sem.clear();
        self.last_ime = None;
        self.last_focus = None;
        self.storage_sent = 0;
        self.copy_gesture_armed = false;
        let options = Options {
            abi_minor: req.abi_minor,
            memory_max_pages: req.memory_max_pages,
            capabilities: unpack_capabilities(req.capabilities),
            resources: req
                .resources
                .into_iter()
                .map(|(bytes, pixels)| Resource { bytes, pixels })
                .collect(),
            storage: req.storage.into_iter().collect::<BTreeMap<_, _>>(),
            storage_quota_bytes: req.storage_quota_bytes,
            fetch: Vec::new(),
            net_origins: req.net_origins,
            clipboard: req.clipboard,
            clock: ClockSource::External,
            random: req.random,
            transport: Transport::External,
            navigation: true,
            identity: crate::ipc::id_grant(req.identity),
            messaging: crate::ipc::id_grant(req.messaging & 0x0F),
            // The high half: 1 a sealed origin, 2 a sealed page (SPEC-K.2.1).
            sealing: match req.messaging >> 4 {
                1 => vy_runtime::Sealing::Origin,
                2 => vy_runtime::Sealing::Page,
                _ => vy_runtime::Sealing::Plain,
            },
            compile_cache: match code_cache {
                None => CompileCache::Off,
                Some(code) => CompileCache::Host { code },
            },
        };
        let hosted = options.compile_cache != CompileCache::Off;
        let pid = std::process::id();
        let mut loaded = Runtime::load(&req.wasm, &req.sha256, options);
        if hosted {
            // A load that failed used no offered code either.
            let report = match &mut loaded {
                Ok(rt) => {
                    let stats = rt.load_stats();
                    ToShell::Code {
                        cached: stats.source == CompileSource::CacheHit,
                        micros: u32::try_from(stats.module_time.as_micros()).unwrap_or(u32::MAX),
                        // Code over the cap is not kept; as a frame it
                        // would not even be read.
                        code: rt
                            .take_code()
                            .filter(|c| c.len() <= crate::ipc::MAX_CODE_BYTES)
                            .unwrap_or_default(),
                    }
                }
                Err(_) => ToShell::Code {
                    cached: false,
                    micros: 0,
                    code: Vec::new(),
                },
            };
            self.send(&report)?;
        }
        let outcome = loaded.and_then(|mut rt| {
            rt.set_clock_ms(req.clock_ms);
            rt.init(req.width, req.height, req.scale).map(|()| rt)
        });
        match outcome {
            Ok(rt) => {
                self.rt = Some(rt);
                // Everything `vy_init` produced, then the answer: a message
                // that answers another is always the last of its batch.
                self.after_call()?;
                self.send(&ToShell::Loaded {
                    ok: true,
                    error: String::new(),
                    pid,
                })
            }
            Err(e) => self.send(&ToShell::Loaded {
                ok: false,
                error: e.to_string(),
                pid,
            }),
        }
    }

    fn tick(&mut self, clock_ms: i64) -> io::Result<()> {
        self.clock_ms = clock_ms;
        let Some(rt) = self.alive() else {
            return self.send(&ToShell::Idle);
        };
        rt.set_clock_ms(clock_ms);
        if !rt.wants_frame() {
            return self.send(&ToShell::Idle);
        }
        let outcome = rt.frame().map(<[u8]>::to_vec);
        match outcome {
            Ok(display_list) => {
                let rt = self.rt.as_mut().expect("alive");
                let stats = rt.last_frame();
                let wants_more = rt.wants_frame();
                let styles: Vec<StyleSpec> = {
                    let text = rt.text_engine_mut();
                    (self.styles_sent + 1..=text.style_count())
                        .filter_map(|id| text.get_style(id as u16))
                        .map(|s| StyleSpec {
                            font: s.font,
                            size_px: s.size_px,
                            weight: i32::from(s.weight),
                            color: s.color,
                        })
                        .collect()
                };
                self.styles_sent += styles.len();
                // What the frame produced first, the frame itself last, so
                // the shell can take `Frame` as the end of the tick's answer.
                self.after_call()?;
                self.send_new_images()?;
                self.send_model_changes()?;
                self.send_tree_and_links()?;
                // A page sent to rest by this frame runs again after it,
                // and is ticked on till then (SPEC-11.3.10).
                let resting = self.rt.as_ref().is_some_and(Runtime::is_suspended);
                self.send(&ToShell::Frame {
                    display_list,
                    styles,
                    wants_more: wants_more || resting,
                    over_budget: stats.over_budget,
                })?;
                // A frame may have suspended the module (SPEC-5.3.3): it
                // rests and runs again (SPEC-11.3.10).
                if self.rt.as_ref().is_some_and(Runtime::is_suspended) {
                    self.rest();
                }
                Ok(())
            }
            // A frame cut short at the hard limit stops nothing: no frame
            // this time, and the page rests if the budget suspended it or
            // is called again for the next (SPEC-11.3.10).
            Err(vy_runtime::Error::OverBudget { .. }) => {
                self.after_call()?;
                if self.rt.as_ref().is_some_and(Runtime::is_suspended) {
                    self.rest();
                }
                self.send(&ToShell::Again)
            }
            Err(e) => {
                self.after_call()?;
                self.stop(&e.to_string())
            }
        }
    }

    /// After a call into the module: a trap or exit stops the page; a
    /// call cut short at the hard limit does not (SPEC-11.3.10); and
    /// everything the call produced goes to the shell.
    fn settle(&mut self, r: Result<(), vy_runtime::Error>) -> io::Result<()> {
        self.after_call()?;
        match r {
            Ok(()) | Err(vy_runtime::Error::OverBudget { .. }) => {
                if self.rt.as_ref().is_some_and(Runtime::is_suspended) {
                    self.rest();
                }
                Ok(())
            }
            Err(e) => self.stop(&e.to_string()),
        }
    }

    /// The page went over its frame budget twice in a row and was
    /// suspended (SPEC-5.3.3): it rests [`REST_MS`] and then runs again
    /// (SPEC-11.3.10). It is never stopped for that: a page that is always
    /// over its budget runs a little now and then, and the user decides
    /// whether to close it.
    fn rest(&mut self) {
        if self.resting.is_none() && !self.stopped {
            self.resting = Some(self.clock_ms + REST_MS);
        }
    }

    /// The rest is over: the page runs again, and what came for it
    /// meanwhile is given to it, in order.
    fn wake(&mut self) -> io::Result<()> {
        self.resting = None;
        if let Some(rt) = self.rt.as_mut() {
            rt.wake();
        }
        for msg in std::mem::take(&mut self.held) {
            if !self.handle(msg)? {
                break;
            }
        }
        Ok(())
    }

    fn stop(&mut self, reason: &str) -> io::Result<()> {
        if self.stopped {
            return Ok(());
        }
        self.stopped = true;
        self.send(&ToShell::Stopped {
            reason: reason.to_string(),
        })
    }

    /// Images the runtime decoded since the last frame (SPEC-6.5.1).
    fn send_new_images(&mut self) -> io::Result<()> {
        let Some(rt) = self.rt.as_ref() else {
            return Ok(());
        };
        let count = rt.image_cache().resource_count();
        let mut ready = Vec::new();
        for id in 1..=count {
            if !self.images_sent.get(id).copied().unwrap_or(true) {
                if let Ok(img) = rt.image_cache().get(id as u16) {
                    ready.push((id as u16, img.clone()));
                }
            }
        }
        for (id, image) in ready {
            self.images_sent[usize::from(id)] = true;
            self.send(&ToShell::Image { id, image })?;
        }
        Ok(())
    }

    /// The models let go and made since the last frame (SPEC-D.5.1,
    /// SPEC-D.5.2): those let go first, so that the shell never holds more
    /// than the page does, then the new ones in the order of their ids.
    fn send_model_changes(&mut self) -> io::Result<()> {
        let Some(rt) = self.rt.as_ref() else {
            return Ok(());
        };
        let models = &rt.image_cache().models;
        let gone: Vec<u32> = self
            .models_sent
            .iter()
            .copied()
            .filter(|&id| models.get(id).is_none())
            .collect();
        let new: Vec<(u32, Vec<u8>)> = models
            .ids()
            .filter(|id| !self.models_sent.contains(id))
            .filter_map(|id| Some((id, models.get(id)?.to_bytes())))
            .collect();
        for id in gone {
            self.models_sent.remove(&id);
            self.send(&ToShell::ModelDrop { id })?;
        }
        for (id, bytes) in new {
            self.models_sent.insert(id);
            self.send(&ToShell::Model { id, bytes })?;
        }
        Ok(())
    }

    fn send_tree_and_links(&mut self) -> io::Result<()> {
        let Some(rt) = self.rt.as_ref() else {
            return Ok(());
        };
        if rt.links() != self.last_links.as_slice() {
            self.last_links = rt.links().to_vec();
            let links = self.last_links.clone();
            self.send(&ToShell::Links(links))?;
        }
        let rt = self.rt.as_ref().expect("checked");
        if rt.semantic_tree() != self.last_sem.as_slice() {
            self.last_sem = rt.semantic_tree().to_vec();
            let nodes = self.last_sem.clone();
            self.send(&ToShell::Semantic(nodes))?;
        }
        Ok(())
    }

    /// Logs, navigations, fetch requests, clipboard, IME and focus changes
    /// since the last call.
    fn after_call(&mut self) -> io::Result<()> {
        let Some(rt) = self.rt.as_mut() else {
            return Ok(());
        };
        let mut out = Vec::new();
        for entry in &rt.logs()[self.logs_sent.min(rt.logs().len())..] {
            out.push(ToShell::Log {
                module: entry.source == LogSource::Module,
                level: entry.level,
                message: entry.message.clone(),
            });
        }
        self.logs_sent = rt.logs().len();
        for n in rt.take_navigations() {
            out.push(ToShell::Navigate {
                url: n.url,
                replace: n.replace,
            });
        }
        for f in rt.take_fetch_requests() {
            out.push(ToShell::FetchRequest {
                id: f.id,
                method: f.method,
                url: f.url,
                body: f.body,
            });
        }
        // Every write, even of the same bytes: the shell puts it on the
        // system clipboard, which may have changed in between.
        if let Some(bytes) = rt.take_clipboard_write() {
            out.push(ToShell::Clipboard(bytes));
        }
        // What the page asked of the lock, in order: a release and a new
        // lock in one call are two requests (SPEC-E.2.2). The main process
        // decides a lock (SPEC-E.2.7).
        for on in rt.take_lock_requests() {
            out.push(ToShell::PointerLock(on));
        }
        // What the page asked of identity (SPEC-G.2.2): this process has
        // no key and makes no assertion (SPEC-G.2.5). The main process
        // goes by the presses it delivered itself, so whether the runtime
        // saw one is not passed on.
        for asked in rt.take_id_requests() {
            out.push(ToShell::IdRequest {
                id: asked.id,
                challenge: asked.challenge,
            });
        }
        // What the page asked of Brev (SPEC appendix J): this process has
        // no key, seals nothing and opens nothing (SPEC-J.2.7); the main
        // process goes by the presses it delivered itself.
        for asked in rt.take_msg_requests() {
            out.push(ToShell::MsgRequest {
                id: asked.id,
                kind: asked.kind.code(),
                bytes: asked.bytes,
            });
        }
        // What the page asked of sound, in order (SPEC appendix F): this
        // process reaches no sound device (SPEC-F.2.9).
        out.extend(sounds_sent(rt.take_sounds()));
        let ime = rt.ime_rect();
        if ime != self.last_ime {
            self.last_ime = ime;
            out.push(ToShell::Ime(ime));
        }
        let focus = rt.focus();
        if focus != self.last_focus {
            self.last_focus = focus;
            out.push(ToShell::Focus(focus));
        }
        for m in &out {
            self.send(m)?;
        }
        Ok(())
    }

    fn send_storage(&mut self) -> io::Result<()> {
        let entries = self.storage_entries();
        self.send(&ToShell::Storage(entries))
    }

    /// The page's storage as the shell saves it, noted as sent.
    fn storage_entries(&mut self) -> Vec<crate::ipc::Entry> {
        match self.rt.as_ref() {
            Some(rt) => {
                self.storage_sent = rt.storage_revision();
                rt.storage()
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect()
            }
            None => Vec::new(),
        }
    }
}

/// The `--tab` entry point: serve the parent over stdin and stdout.
/// Stdout carries frames only; the parent reads nothing else from it. A
/// tab process opens no file after its lockdown (SPEC-9.1.3): recording
/// and replay are the main process's (`crate::process::spawn_process`).
pub fn main() -> io::Result<()> {
    // What the lockdown before this call applied; a process that was not
    // locked down says so.
    let report = crate::sandbox::applied()
        .cloned()
        .unwrap_or_else(|| crate::sandbox::Report {
            layers: Vec::new(),
            warnings: vec!["the tab process was not locked down".into()],
        });
    let stdin = io::stdin().lock();
    let stdout = io::stdout().lock();
    TabLoop::new(crate::ipc::PipeTransport::new(stdin, stdout))
        .with_sandbox_report(report)
        .run()
}

/// The messages for what a page asked of sound in one call, in order.
/// Plays asked for one right after the other go in one, so that they begin
/// together (SPEC-11.3.6).
fn sounds_sent(sounds: Vec<vy_runtime::Sound>) -> Vec<ToShell> {
    let mut out: Vec<ToShell> = Vec::new();
    for sound in sounds {
        let vy_runtime::Sound::Play {
            id,
            left,
            right,
            pitch,
        } = sound
        else {
            out.push(ToShell::Sound(sound));
            continue;
        };
        let play = (id, [left, right, pitch]);
        match out.last_mut() {
            Some(ToShell::Plays(run)) if run.len() < vy_abi::snd::MAX_PLAYS_PER_FRAME as usize => {
                run.push(play);
            }
            _ => out.push(ToShell::Plays(vec![play])),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    /// SPEC-11.3.6: plays next to each other go in one message, in order,
    /// and never more in one than the window takes.
    #[test]
    fn spec_11_3_6_plays_next_to_each_other_go_together() {
        use vy_ipc::ToShell;
        use vy_runtime::Sound;
        let play = |id| Sound::Play {
            id,
            left: 1,
            right: 2,
            pitch: 1000,
        };
        let sent = super::sounds_sent(vec![play(1), play(2), Sound::Drop { id: 1 }, play(3)]);
        let how = [1, 2, 1000];
        assert_eq!(
            sent,
            [
                ToShell::Plays(vec![(1, how), (2, how)]),
                ToShell::Sound(Sound::Drop { id: 1 }),
                ToShell::Plays(vec![(3, how)]),
            ]
        );
        let sent = super::sounds_sent((0..65).map(play).collect());
        assert!(matches!(&sent[..], [ToShell::Plays(a), ToShell::Plays(b)]
            if a.len() == 64 && b.len() == 1));
        assert!(sent.iter().all(|m| ToShell::decode(&m.encode()).is_ok()));
    }

    use super::*;
    use crate::ipc::ChannelTransport;
    use crate::process::{channel_sink, spawn_thread, Inbound, TabEvent};
    use std::path::Path;
    use std::sync::mpsc;
    use std::time::Duration;
    use vy_runtime::RandomSource;

    /// `target/wasm/<name>.wasm`, built by `tools/build_modules.sh`.
    pub(crate) fn module(name: &str) -> Vec<u8> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/wasm")
            .join(format!("{name}.wasm"));
        std::fs::read(&path).unwrap_or_else(|e| {
            panic!(
                "{}: {e}\nrun tools/build_modules.sh before cargo test",
                path.display()
            )
        })
    }

    /// A load request for `wasm` at 800 × 600, no capabilities, the
    /// headless random seed.
    pub(crate) fn load_request(wasm: Vec<u8>, capabilities: u8) -> LoadRequest {
        LoadRequest {
            sha256: vy_runtime::sha256(&wasm),
            wasm,
            abi_minor: vy_abi::ABI_MINOR,
            memory_max_pages: 64,
            capabilities,
            resources: Vec::new(),
            storage: Vec::new(),
            storage_quota_bytes: 1 << 20,
            net_origins: Vec::new(),
            random: RandomSource::default(),
            width: 800,
            height: 600,
            scale: 1.0,
            clock_ms: 0,
            clipboard: None,
            identity: crate::ipc::ID_OFF,
            messaging: crate::ipc::ID_OFF,
        }
    }

    /// Run the loop on a thread over channels and return the shell's ends.
    fn start() -> (
        mpsc::Sender<Vec<u8>>,
        mpsc::Receiver<Vec<u8>>,
        std::thread::JoinHandle<()>,
    ) {
        let (to_tab, tab_rx) = mpsc::channel();
        let (tab_tx, from_tab) = mpsc::channel();
        let h = std::thread::spawn(move || {
            TabLoop::new(ChannelTransport {
                tx: tab_tx,
                rx: tab_rx,
            })
            .run()
            .unwrap();
        });
        (to_tab, from_tab, h)
    }

    fn recv(rx: &mpsc::Receiver<Vec<u8>>) -> ToShell {
        ToShell::decode(&rx.recv_timeout(Duration::from_secs(20)).expect("a message")).unwrap()
    }

    /// Messages until one satisfies `stop`, that one included.
    fn recv_until(rx: &mpsc::Receiver<Vec<u8>>, stop: impl Fn(&ToShell) -> bool) -> Vec<ToShell> {
        let mut out = Vec::new();
        loop {
            let m = recv(rx);
            let done = stop(&m);
            out.push(m);
            if done {
                return out;
            }
        }
    }

    /// A page whose every frame is over its budget and that asks for the
    /// next: 3 million turns of a loop (over 8 ms of fuel, under the hard
    /// limit), and an event that asks for a frame and logs that it came.
    fn always_over() -> Vec<u8> {
        wat::parse_str(
            r#"(module
                (import "vy" "request_frame" (func $more))
                (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (data (i32.const 0) "event")
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                    call $more
                    i32.const 0)
                (func (export "vy_frame") (param i32) (result i32)
                    (local $i i32)
                    (local.set $i (i32.const 3000000))
                    (block (loop
                        (br_if 1 (i32.eqz (local.get $i)))
                        (local.set $i (i32.sub (local.get $i) (i32.const 1)))
                        (br 0)))
                    call $more
                    i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                    (if (i32.eq (local.get 0) (i32.const 1)) (then
                        (drop (call $log (i32.const 0) (i32.const 0) (i32.const 5)))))
                    i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap()
    }

    /// SPEC-11.3.10, SPEC-5.3.3: a page that goes over its frame budget
    /// twice in a row is suspended, rests [`REST_MS`] and runs again; it is
    /// never stopped for it. While it rests the shell's ticks are answered
    /// `Again`, which keeps them coming, and what comes for it is held,
    /// and it is given that when it runs again, before its next frame.
    #[test]
    fn spec_11_3_10_a_page_over_its_budget_rests_and_runs_again() {
        let (tx, rx, h) = start();
        tx.send(ToTab::Load(Box::new(load_request(always_over(), 0))).encode())
            .unwrap();
        recv_until(&rx, |m| matches!(m, ToShell::Loaded { ok: true, .. }));
        let frame =
            |m: &ToShell| matches!(m, ToShell::Frame { .. } | ToShell::Idle | ToShell::Again);
        let stopped = |msgs: &[ToShell]| msgs.iter().any(|m| matches!(m, ToShell::Stopped { .. }));
        let mut clock = 0;
        // Twice over in a row: the second frame suspends it, and it rests.
        for _ in 0..2 {
            clock += 16;
            tx.send(ToTab::Tick { clock_ms: clock }.encode()).unwrap();
            let msgs = recv_until(&rx, frame);
            assert!(matches!(
                msgs.last(),
                Some(ToShell::Frame {
                    over_budget: true,
                    ..
                })
            ));
            assert!(!stopped(&msgs));
        }
        let rested_at = clock;
        // While it rests: no frame, the ticks kept coming, and an event
        // is held.
        clock += 16;
        tx.send(
            ToTab::Event {
                kind: 1,
                a: 0,
                b: 0,
                c: 0,
                d: 0,
                clock_ms: clock,
            }
            .encode(),
        )
        .unwrap();
        tx.send(ToTab::Tick { clock_ms: clock }.encode()).unwrap();
        let msgs = recv_until(&rx, frame);
        assert_eq!(msgs.last(), Some(&ToShell::Again), "{msgs:?}");
        assert!(!stopped(&msgs));
        // After the rest it runs again: the held event first, then a frame.
        clock = rested_at + REST_MS;
        tx.send(ToTab::Tick { clock_ms: clock }.encode()).unwrap();
        let msgs = recv_until(&rx, frame);
        assert!(!stopped(&msgs), "{msgs:?}");
        assert!(
            matches!(msgs.last(), Some(ToShell::Frame { .. })),
            "{msgs:?}"
        );
        let logs: Vec<&str> = msgs
            .iter()
            .filter_map(|m| match m {
                ToShell::Log { message, .. } => Some(message.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            logs.iter().any(|l| l.contains("frames again after a rest")),
            "{logs:?}"
        );
        assert!(logs.contains(&"event"), "{logs:?}");
        tx.send(ToTab::Shutdown.encode()).unwrap();
        h.join().unwrap();
    }

    /// SPEC-9.1.1, SPEC-5.1.1, SPEC-5.1.2, SPEC-6.2.1: a load answers
    /// `Loaded`, the first tick after it carries a frame (init wants one)
    /// with the page's styles, the tree and the logs follow, a second tick
    /// is `Idle` for a static page, and a shutdown yields the storage and
    /// ends the loop.
    #[test]
    fn spec_9_1_1_tab_loop_serves_frames() {
        let (tx, rx, h) = start();
        let req = load_request(module("hello"), 0);
        tx.send(ToTab::Load(Box::new(req)).encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Loaded { .. }));
        assert_eq!(
            msgs.last(),
            Some(&ToShell::Loaded {
                ok: true,
                error: String::new(),
                pid: std::process::id()
            })
        );
        assert!(msgs.iter().any(
            |m| matches!(m, ToShell::Log { module: true, message, .. } if message == "hello: init")
        ));
        tx.send(ToTab::Tick { clock_ms: 16 }.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Frame { .. }));
        let frame = msgs
            .iter()
            .find_map(|m| match m {
                ToShell::Frame {
                    display_list,
                    styles,
                    wants_more,
                    over_budget,
                } => Some((
                    display_list.clone(),
                    styles.clone(),
                    *wants_more,
                    *over_budget,
                )),
                _ => None,
            })
            .expect("a frame");
        assert!(vy_dl::decode(&frame.0).unwrap().len() > 2);
        assert!(!frame.1.is_empty(), "hello registers text styles");
        assert!(!frame.2, "hello is static");
        assert!(!frame.3);
        assert!(msgs
            .iter()
            .any(|m| matches!(m, ToShell::Semantic(n) if n.len() == 3)));
        tx.send(ToTab::Tick { clock_ms: 32 }.encode()).unwrap();
        assert_eq!(recv(&rx), ToShell::Idle);
        tx.send(ToTab::Shutdown.encode()).unwrap();
        assert_eq!(recv(&rx), ToShell::Storage(vec![]));
        assert!(rx.recv().is_err(), "the loop ended");
        h.join().unwrap();
    }

    /// SPEC-9.4.1, SPEC-11.2.2: a load that fails (wrong hash, not a
    /// module) answers `Loaded { ok: false }` with the reason and the
    /// loop keeps serving; a module that traps stops the page with the
    /// reason, after which ticks are idle, and the loop still answers.
    #[test]
    fn spec_11_2_2_failures_are_answered_not_fatal() {
        let (tx, rx, h) = start();
        let mut bad = load_request(module("hello"), 0);
        bad.sha256 = [0; 32];
        tx.send(ToTab::Load(Box::new(bad)).encode()).unwrap();
        match recv(&rx) {
            ToShell::Loaded { ok, error, .. } => {
                assert!(!ok);
                assert!(error.contains("SPEC-9.4.1"), "{error}");
            }
            other => panic!("{other:?}"),
        }
        tx.send(ToTab::Tick { clock_ms: 0 }.encode()).unwrap();
        assert_eq!(recv(&rx), ToShell::Idle);
        let garbage = load_request(b"not wasm".to_vec(), 0);
        tx.send(ToTab::Load(Box::new(garbage)).encode()).unwrap();
        assert!(matches!(recv(&rx), ToShell::Loaded { ok: false, .. }));

        let trapping = wat::parse_str(
            r#"(module
                (memory (export "memory") 1)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) unreachable)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        tx.send(ToTab::Load(Box::new(load_request(trapping, 0))).encode())
            .unwrap();
        assert!(matches!(recv(&rx), ToShell::Loaded { ok: true, .. }));
        tx.send(ToTab::Tick { clock_ms: 0 }.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Stopped { .. }));
        assert!(matches!(
            msgs.last(),
            Some(ToShell::Stopped { reason }) if reason.contains("trapped")
        ));
        tx.send(ToTab::Tick { clock_ms: 16 }.encode()).unwrap();
        assert_eq!(recv(&rx), ToShell::Idle, "a dead page is idle");
        tx.send(
            ToTab::Event {
                kind: 2,
                a: 0,
                b: 0,
                c: 1,
                d: 0,
                clock_ms: 16,
            }
            .encode(),
        )
        .unwrap();
        tx.send(ToTab::Shutdown.encode()).unwrap();
        assert_eq!(recv(&rx), ToShell::Storage(vec![]));
        h.join().unwrap();
    }

    /// SPEC-5.2.7, SPEC-5.2.10, SPEC-5.2.9: the chat page's `fetch_begin`
    /// comes out as a `FetchRequest` the shell answers; `navigate` from
    /// the document page comes out as `Navigate`; storage written by the
    /// settings page comes back in `Storage` on suspend.
    #[test]
    fn spec_5_2_7_requests_cross_the_boundary() {
        let (tx, rx, h) = start();
        let mut req = load_request(
            module("chat"),
            pack_capabilities(Capabilities::from_names(["ime", "net"]).unwrap()),
        );
        req.net_origins = vec!["https://chat.example".into()];
        tx.send(ToTab::Load(Box::new(req)).encode()).unwrap();
        recv_until(&rx, |m| matches!(m, ToShell::Loaded { .. }));
        tx.send(ToTab::Tick { clock_ms: 0 }.encode()).unwrap();
        recv_until(&rx, |m| matches!(m, ToShell::Frame { .. }));
        // Tab to the composer, type, Enter: the page posts the message.
        let key = |code: i32, clock_ms: i64| ToTab::Event {
            kind: vy_abi::event::KEY_DOWN,
            a: code,
            b: 0,
            c: 0,
            d: 0,
            clock_ms,
        };
        tx.send(key(vy_abi::key::TAB, 16).encode()).unwrap();
        tx.send(
            ToTab::TextInput {
                text: "Hej".into(),
                clock_ms: 32,
            }
            .encode(),
        )
        .unwrap();
        tx.send(key(vy_abi::key::ENTER, 48).encode()).unwrap();
        tx.send(ToTab::Tick { clock_ms: 64 }.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Frame { .. }));
        let fetch = msgs
            .iter()
            .find_map(|m| match m {
                ToShell::FetchRequest {
                    id, method, url, ..
                } => Some((*id, *method, url.clone())),
                _ => None,
            })
            .expect("the page asked for a request");
        assert_eq!(
            fetch,
            (
                1,
                vy_abi::method::POST,
                "https://chat.example/api/messages".into()
            )
        );
        tx.send(
            ToTab::FetchResponse {
                id: 1,
                status: 200,
                body: b"ok".to_vec(),
            }
            .encode(),
        )
        .unwrap();
        tx.send(ToTab::Tick { clock_ms: 80 }.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Frame { .. }));
        assert!(msgs.iter().any(|m| matches!(
            m,
            ToShell::Semantic(nodes) if nodes.iter().any(|n| n.text.ends_with("levererat: Hej"))
        )));
        tx.send(ToTab::Shutdown.encode()).unwrap();
        recv_until(&rx, |m| matches!(m, ToShell::Storage(_)));
        h.join().unwrap();

        let (tx, rx, h) = start();
        let req = load_request(
            module("settings"),
            pack_capabilities(Capabilities::from_names(["storage"]).unwrap()),
        );
        tx.send(ToTab::Load(Box::new(req)).encode()).unwrap();
        recv_until(&rx, |m| matches!(m, ToShell::Loaded { .. }));
        tx.send(ToTab::Tick { clock_ms: 0 }.encode()).unwrap();
        recv_until(&rx, |m| matches!(m, ToShell::Frame { .. }));
        tx.send(
            ToTab::Event {
                kind: vy_abi::event::POINTER_DOWN,
                a: 35_400,
                b: 15_600,
                c: 1,
                d: 0,
                clock_ms: 16,
            }
            .encode(),
        )
        .unwrap();
        tx.send(ToTab::Suspend.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Storage(_)));
        assert!(matches!(msgs.last(), Some(ToShell::Storage(e)) if !e.is_empty()));
        tx.send(ToTab::Shutdown.encode()).unwrap();
        recv_until(&rx, |m| matches!(m, ToShell::Storage(_)));
        h.join().unwrap();

        let (tx, rx, h) = start();
        tx.send(ToTab::Load(Box::new(load_request(module("document"), 0))).encode())
            .unwrap();
        recv_until(&rx, |m| matches!(m, ToShell::Loaded { .. }));
        tx.send(ToTab::Tick { clock_ms: 0 }.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Frame { .. }));
        assert!(msgs
            .iter()
            .any(|m| matches!(m, ToShell::Links(l) if l.len() > 5)));
        // Tab to the first link, Enter: the page navigates.
        tx.send(key(vy_abi::key::TAB, 16).encode()).unwrap();
        tx.send(key(vy_abi::key::ENTER, 32).encode()).unwrap();
        tx.send(ToTab::Tick { clock_ms: 48 }.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Frame { .. } | ToShell::Idle));
        assert!(msgs.iter().any(|m| matches!(
            m,
            ToShell::Navigate { url, replace: false } if url == "vy://docs.example/personer/maja-ek"
        )), "{msgs:?}");
        tx.send(ToTab::Shutdown.encode()).unwrap();
        h.join().unwrap();
    }

    /// SPEC-9.5.4: asked to save, the tab answers once: with the page's
    /// storage when the page has changed it since the tab last sent it,
    /// and with a frame that says "unchanged" when it has not, also for a
    /// page started with storage from an earlier visit; `vy_suspend` is
    /// not called for it (the tab is not being hidden, SPEC-5.1.5). The
    /// shutdown's answer is still the whole storage, after `vy_suspend`.
    #[test]
    fn spec_9_5_4_a_save_is_answered_only_with_changes() {
        // On every key down: `state_put("k", [keycode])`; `vy_suspend`
        // puts the last keycode under "s".
        let wasm = wat::parse_str(
            r#"(module
                (import "vy" "state_put" (func $put (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (data (i32.const 16) "k")
                (data (i32.const 20) "s")
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                    (if (i32.eq (local.get 0) (i32.const 5))
                        (then
                            (i32.store8 (i32.const 32) (local.get 1))
                            (drop (call $put (i32.const 16) (i32.const 1) (i32.const 32) (i32.const 1)))))
                    i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32)
                    (drop (call $put (i32.const 20) (i32.const 1) (i32.const 32) (i32.const 1)))
                    i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        assert_eq!(vy_abi::event::KEY_DOWN, 5);
        let key_down = |code: i32, clock_ms: i64| {
            ToTab::Event {
                kind: vy_abi::event::KEY_DOWN,
                a: code,
                b: 0,
                c: 0,
                d: 0,
                clock_ms,
            }
            .encode()
        };
        let old = (b"old".to_vec(), b"1".to_vec());
        let (tx, rx, h) = start();
        let mut req = load_request(
            wasm,
            pack_capabilities(Capabilities::from_names(["storage"]).unwrap()),
        );
        req.storage = vec![old.clone()];
        tx.send(ToTab::Load(Box::new(req)).encode()).unwrap();
        recv_until(&rx, |m| matches!(m, ToShell::Loaded { .. }));
        // What a tick is answered with ends what the ask before it gave.
        let until_tick_answer = |clock_ms: i64| {
            tx.send(ToTab::Tick { clock_ms }.encode()).unwrap();
            recv_until(&rx, |m| matches!(m, ToShell::Frame { .. } | ToShell::Idle))
        };
        let snapshots = |msgs: &[ToShell]| {
            msgs.iter()
                .filter(|m| matches!(m, ToShell::StorageSnapshot(_)))
                .count()
        };
        let unchanged = |msgs: &[ToShell]| {
            msgs.iter()
                .filter(|m| matches!(m, ToShell::StorageUnchanged))
                .count()
        };
        until_tick_answer(0);
        // Nothing stored since the load: the answer says so, without the
        // storage.
        tx.send(ToTab::SaveStorage.encode()).unwrap();
        let msgs = until_tick_answer(16);
        assert_eq!(
            (snapshots(&msgs), unchanged(&msgs)),
            (0, 1),
            "unchanged storage"
        );
        // A change: the whole storage, without `vy_suspend`.
        tx.send(key_down(4, 32)).unwrap();
        tx.send(ToTab::SaveStorage.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::StorageSnapshot(_)));
        assert_eq!(
            msgs.last(),
            Some(&ToShell::StorageSnapshot(vec![
                (b"k".to_vec(), vec![4]),
                old.clone()
            ]))
        );
        assert_eq!(unchanged(&msgs), 0, "one answer to an ask");
        // Asked again with nothing new: unchanged.
        tx.send(ToTab::SaveStorage.encode()).unwrap();
        let msgs = until_tick_answer(48);
        assert_eq!((snapshots(&msgs), unchanged(&msgs)), (0, 1), "already sent");
        // The shutdown's answer is the last word, after `vy_suspend`.
        tx.send(key_down(5, 64)).unwrap();
        tx.send(ToTab::Shutdown.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Storage(_)));
        assert_eq!(
            msgs.last(),
            Some(&ToShell::Storage(vec![
                (b"k".to_vec(), vec![5]),
                old,
                (b"s".to_vec(), vec![5])
            ]))
        );
        assert_eq!(snapshots(&msgs), 0);
        h.join().unwrap();
    }

    /// SPEC-8.2.4, SPEC-5.2.12, SPEC-5.3.1: a `clipboard_write` while the
    /// page handles a copy gesture (the `KEY_DOWN` that follows a
    /// `CopyGesture`) succeeds without the `clipboard` capability and
    /// comes out as `Clipboard`; the same write on any other event is
    /// `E_DENIED` and logged, and the grant is spent by the one event:
    /// a `CopyGesture` arms exactly the next event, whatever it is.
    #[test]
    fn spec_8_2_4_copy_gesture_grants_clipboard_write() {
        // On every event: `clipboard_write("kopia")`, then a redraw request.
        let wasm = wat::parse_str(
            r#"(module
                (import "vy" "clipboard_write" (func $cw (param i32 i32) (result i32)))
                (memory (export "memory") 1)
                (data (i32.const 16) "kopia")
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                    (drop (call $cw (i32.const 16) (i32.const 5)))
                    i32.const 1)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        let (tx, rx, h) = start();
        let mut req = load_request(wasm, 0);
        req.clipboard = Some(Vec::new());
        tx.send(ToTab::Load(Box::new(req)).encode()).unwrap();
        recv_until(&rx, |m| matches!(m, ToShell::Loaded { .. }));
        let key = |code: i32, modifiers: i32, clock_ms: i64| ToTab::Event {
            kind: vy_abi::event::KEY_DOWN,
            a: code,
            b: modifiers,
            c: 0,
            d: 0,
            clock_ms,
        };
        // Without a gesture: denied and logged, nothing written.
        tx.send(key(crate::shell::hid::C, vy_abi::modifier::CTRL, 16).encode())
            .unwrap();
        tx.send(ToTab::Tick { clock_ms: 32 }.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Frame { .. } | ToShell::Idle));
        assert!(
            msgs.iter().any(|m| matches!(
                m,
                ToShell::Log { module: false, message, .. }
                    if message.starts_with("clipboard_write: E_DENIED")
            )),
            "{msgs:?}"
        );
        assert!(!msgs.iter().any(|m| matches!(m, ToShell::Clipboard(_))));
        // With the gesture: written, and the write comes out.
        tx.send(ToTab::CopyGesture.encode()).unwrap();
        tx.send(key(crate::shell::hid::C, vy_abi::modifier::CTRL, 48).encode())
            .unwrap();
        tx.send(ToTab::Tick { clock_ms: 64 }.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Frame { .. } | ToShell::Idle));
        assert!(
            msgs.iter()
                .any(|m| matches!(m, ToShell::Clipboard(b) if b == b"kopia")),
            "{msgs:?}"
        );
        // The grant was for that one event: the next write is denied again.
        tx.send(key(crate::shell::hid::X, vy_abi::modifier::CTRL, 80).encode())
            .unwrap();
        tx.send(ToTab::Tick { clock_ms: 96 }.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Frame { .. } | ToShell::Idle));
        assert!(!msgs.iter().any(|m| matches!(m, ToShell::Clipboard(_))));
        assert_eq!(
            msgs.iter()
                .filter(|m| matches!(
                    m,
                    ToShell::Log { message, .. } if message.starts_with("clipboard_write: E_DENIED")
                ))
                .count(),
            1
        );
        // A gesture arms exactly the next event, whatever it is: a pointer
        // move spends it and the key after it is denied.
        tx.send(ToTab::CopyGesture.encode()).unwrap();
        tx.send(
            ToTab::Event {
                kind: vy_abi::event::POINTER_MOVE,
                a: 100,
                b: 100,
                c: 0,
                d: 0,
                clock_ms: 112,
            }
            .encode(),
        )
        .unwrap();
        tx.send(key(crate::shell::hid::C, vy_abi::modifier::CTRL, 128).encode())
            .unwrap();
        tx.send(ToTab::Tick { clock_ms: 144 }.encode()).unwrap();
        let msgs = recv_until(&rx, |m| matches!(m, ToShell::Frame { .. } | ToShell::Idle));
        assert_eq!(
            msgs.iter()
                .filter(|m| matches!(m, ToShell::Clipboard(_)))
                .count(),
            1,
            "the move wrote, the key did not: {msgs:?}"
        );
        assert!(msgs.iter().any(|m| matches!(
            m,
            ToShell::Log { message, .. } if message.starts_with("clipboard_write: E_DENIED")
        )));
        tx.send(ToTab::Shutdown.encode()).unwrap();
        recv_until(&rx, |m| matches!(m, ToShell::Storage(_)));
        h.join().unwrap();
    }

    /// SPEC-9.1.3: a loop given its process's sandbox report sends it just
    /// before it handles the first load, before anything `vy_init` says,
    /// and never again; a tick before that is answered as usual.
    #[test]
    fn spec_9_1_3_sandbox_reported_before_the_first_load() {
        let (to_tab, tab_rx) = mpsc::channel();
        let (tab_tx, rx) = mpsc::channel();
        let report = crate::sandbox::Report {
            layers: vec!["seccomp allowlist".into()],
            warnings: vec!["landlock: not supported".into()],
        };
        let sent = report.clone();
        let h = std::thread::spawn(move || {
            TabLoop::new(ChannelTransport {
                tx: tab_tx,
                rx: tab_rx,
            })
            .with_sandbox_report(sent)
            .run()
            .unwrap();
        });
        to_tab.send(ToTab::Tick { clock_ms: 0 }.encode()).unwrap();
        assert_eq!(recv(&rx), ToShell::Idle);
        for expected in [1, 0] {
            to_tab
                .send(ToTab::Load(Box::new(load_request(module("hello"), 0))).encode())
                .unwrap();
            let msgs = recv_until(&rx, |m| matches!(m, ToShell::Loaded { .. }));
            let reports = msgs
                .iter()
                .filter(|m| matches!(m, ToShell::Sandbox(_)))
                .count();
            assert_eq!(reports, expected, "{msgs:?}");
            if expected == 1 {
                assert_eq!(msgs[0], ToShell::Sandbox(report.clone()), "first");
            }
        }
        to_tab.send(ToTab::Shutdown.encode()).unwrap();
        recv_until(&rx, |m| matches!(m, ToShell::Storage(_)));
        h.join().unwrap();
    }

    /// `spawn_thread` wires the same loop to the shell's inbox.
    #[test]
    fn thread_tab_reports_to_the_inbox() {
        let (sink, inbox) = mpsc::channel::<TabEvent>();
        let conn = spawn_thread(7, channel_sink(sink)).unwrap();
        assert!(conn.send(&ToTab::Load(Box::new(load_request(module("hello"), 0)))));
        loop {
            let (id, ev) = inbox.recv_timeout(Duration::from_secs(20)).unwrap();
            assert_eq!(id, 7);
            match ev {
                Inbound::Message(ToShell::Loaded { ok, .. }) => {
                    assert!(ok);
                    break;
                }
                Inbound::Message(ToShell::Log { .. }) => {}
                other => panic!("{other:?}"),
            }
        }
        conn.shutdown();
        let mut gone = false;
        while let Ok((_, ev)) = inbox.recv_timeout(Duration::from_secs(5)) {
            if matches!(ev, Inbound::Gone { error: None }) {
                gone = true;
                break;
            }
        }
        assert!(gone);
    }
}
